//! Ref lifecycle decisions shared by the desktop owner and Core adapters.
use crate::actor_v2::{endpoint::ExecutionHost, service_policy::ServicePhase};
use chimera_core_manager::CoreKind;

use chimera_config::application::ChimeraAppConfig;
/// Whether the application has proven which host owns the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ownership {
    /// Nothing rules out a second instance on the other host.
    Unproven,
    /// `host` owns the runtime, and the other host is proven not to hold one.
    Established { host: ExecutionHost },
}

/// The host the core should run on. `enable_service_mode` is a preference:
/// the core runs on the service host while the service is usable — the
/// daemon is `Ready` (installed, running and through the version gate) and has
/// not failed to run the core since — and locally once it is known not to
/// be, so an unusable service never leaves the user without a core (#5443).
/// While that cannot be told (`service` is `None`: a transition, or a probe
/// that failed) the core stays on `current`.
///
/// Every path that decides a host resolves it here: startup and explicit
/// starts from the phase their own probe just published, saves and retries
/// from the phase last published. None of them installs or starts the daemon
/// to make Service usable; only an explicit service action or switching
/// service mode on does.
pub(crate) fn effective_host(
    application: &ChimeraAppConfig,
    service: Option<bool>,
    current: ExecutionHost,
) -> ExecutionHost {
    match (application.enable_service_mode, service) {
        (true, Some(true)) => ExecutionHost::Service,
        (true, None) => current,
        _ => ExecutionHost::Local,
    }
}

/// A connection retry budget, separate from the OS daemon restart budget the
/// `ServiceActor` keeps: this one bounds IPC reconnections, that one bounds
/// elevated daemon starts, and a caller can exhaust either without touching
/// the other. Success does not re-arm it: repeated disconnects cannot create
/// a restart loop. Explicit Service selection/start re-arms recovery.
#[derive(Default)]
pub struct ServiceRecovery {
    attempts: u8,
    suppressed: bool,
    /// Ticks queue up behind a long attempt, so the first one after it would
    /// otherwise fire the next one immediately. This is what makes the
    /// interval a floor between attempts rather than between their starts.
    next_attempt: Option<tokio::time::Instant>,
    // Chimera observes host changes through a compatibility port.
    owner: Option<ExecutionHost>,
}

/// The connection attempts allowed before explicit service selection re-arms recovery.
const RECOVERY_BUDGET: u8 = 3;

impl ServiceRecovery {
    /// Explicit service selection or start re-arms connection recovery.
    pub fn rearm(&mut self) {
        self.attempts = 0;
        self.suppressed = false;
        self.next_attempt = None;
    }

    /// A terminal connection failure pauses automatic reconnection.
    fn pause(&mut self) {
        self.suppressed = true;
    }

    /// Leaving the service host or explicitly stopping its daemon suppresses reconnection.
    pub fn suppress(&mut self) {
        self.suppressed = true;
    }

    pub fn armed(&self) -> bool {
        !self.suppressed && self.attempts < RECOVERY_BUDGET
    }

    pub fn follow_host(&mut self, host: ExecutionHost) {
        if self.owner == Some(host) {
            return;
        }
        self.owner = Some(host);
        match host {
            ExecutionHost::Service => self.rearm(),
            ExecutionHost::Local => self.suppress(),
        }
    }

    pub fn blocks_handoff(&self, endpoint_degraded: bool) -> bool {
        self.owner == Some(ExecutionHost::Service) && self.armed() && endpoint_degraded
    }

    pub fn due(&self, endpoint_degraded: bool, closing: bool) -> bool {
        self.blocks_handoff(endpoint_degraded)
            && !closing
            && self
                .next_attempt
                .is_none_or(|at| tokio::time::Instant::now() >= at)
    }

    /// Atomically consume one budget slot only when the selected endpoint
    /// still needs recovery. The caller holds its existing owner lock.
    pub fn begin(&mut self, endpoint_degraded: bool, closing: bool) -> bool {
        if !self.due(endpoint_degraded, closing) {
            return false;
        }
        self.attempts += 1;
        true
    }

    pub fn finish_attempt(&mut self, failed: bool, terminal_error: bool, endpoint_degraded: bool) {
        self.next_attempt = Some(tokio::time::Instant::now() + super::RECOVERY_INTERVAL);
        if terminal_error {
            self.pause();
        }
        if self.attempts >= RECOVERY_BUDGET && (failed || endpoint_degraded) {
            tracing::warn!(
                "service endpoint recovery budget spent; explicitly select or start Service to re-arm"
            );
        }
    }
}

/// Whether the service host can run the core, given the daemon's `phase`
/// and the ready generation read with it: `None` while that cannot be
/// told.
pub fn service_usable(phase: ServicePhase, generation: u64, failed: Option<u64>) -> Option<bool> {
    phase
        .readiness()
        .map(|ready| ready && failed != Some(generation))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartIntent {
    Owed,
    NotOwed,
}

/// The selected executable is desired state, not a proof of what is running.
/// This is ref replace_binary's stop/restart decision, with the caller
/// supplying its authoritative stopped/active-kind evidence.
pub fn binary_replacement(
    not_proven_stopped: bool,
    applied_kind: Option<CoreKind>,
    target_kind: CoreKind,
) -> (bool, RestartIntent) {
    let needs_stop =
        not_proven_stopped && (applied_kind.is_none() || applied_kind == Some(target_kind));
    (
        needs_stop,
        if needs_stop {
            RestartIntent::Owed
        } else {
            RestartIntent::NotOwed
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_generation_does_not_convert_unknown_readiness_to_false() {
        assert_eq!(service_usable(ServicePhase::Unknown, 8, Some(8)), None);
        assert_eq!(service_usable(ServicePhase::Ready, 8, Some(8)), Some(false));
        assert_eq!(service_usable(ServicePhase::Ready, 9, Some(8)), Some(true));
    }

    #[test]
    fn ref_recovery_budget_does_not_rearm_on_same_host_or_success() {
        let mut recovery = ServiceRecovery::default();
        recovery.follow_host(ExecutionHost::Service);
        for _ in 0..RECOVERY_BUDGET {
            assert!(recovery.begin(true, false));
        }
        recovery.finish_attempt(false, false, false);
        recovery.follow_host(ExecutionHost::Service);
        assert!(!recovery.armed());
        recovery.rearm();
        assert!(recovery.armed());
        assert!(recovery.begin(true, false));
        recovery.finish_attempt(false, true, true);
        assert!(!recovery.armed());
    }

    #[test]
    fn replacement_stops_an_unknown_running_binary_but_not_an_unrelated_proven_one() {
        assert_eq!(
            binary_replacement(true, None, CoreKind::Mihomo),
            (true, RestartIntent::Owed)
        );
        assert_eq!(
            binary_replacement(true, Some(CoreKind::ClashRust), CoreKind::Mihomo),
            (false, RestartIntent::NotOwed)
        );
        assert_eq!(
            binary_replacement(false, None, CoreKind::Mihomo),
            (false, RestartIntent::NotOwed)
        );
    }
}
