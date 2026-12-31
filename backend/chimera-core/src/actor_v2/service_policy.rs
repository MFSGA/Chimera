//! ServiceActor readiness, restart policy and desktop health monitoring.
use std::sync::atomic::{AtomicU64, Ordering};

pub use super::service_actor::ServicePhase;

/// The desktop IPC monitor must discard probes from retired rounds.
#[derive(Debug, Default)]
pub struct ServiceHealthRounds {
    revision: AtomicU64,
}

impl ServiceHealthRounds {
    pub const fn new() -> Self {
        Self {
            revision: AtomicU64::new(0),
        }
    }

    /// Idempotently enable/disable monitoring. Odd generations are enabled;
    /// each transition invalidates all tokens from earlier generations.
    pub fn set_enabled(&self, enabled: bool) -> Option<u64> {
        loop {
            let current = self.revision.load(Ordering::Acquire);
            let was_enabled = current & 1 == 1;
            if was_enabled == enabled {
                return enabled.then_some(current);
            }
            let next = current
                .checked_add(1)
                .expect("Service health generation must not wrap");
            if self
                .revision
                .compare_exchange(current, next, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                return enabled.then_some(next);
            }
        }
    }

    /// A delayed probe or queued tick can only publish in its original round.
    pub fn is_current(&self, round: u64) -> bool {
        round & 1 == 1 && self.revision.load(Ordering::Acquire) == round
    }
}

/// A probe is Ready only when the daemon is compatible AND the service
/// actually owns the runtime (a Chimera-specific authority proof).
/// V1 status or failed probes must never be a stop or version proof.
pub fn phase_for_probe(
    status: chimera_ipc::types::ServiceStatus,
    compatible: bool,
    runtime_owned: bool,
) -> ServicePhase {
    match status {
        chimera_ipc::types::ServiceStatus::Running if compatible && runtime_owned => {
            ServicePhase::Ready
        }
        chimera_ipc::types::ServiceStatus::Running => ServicePhase::Incompatible,
        chimera_ipc::types::ServiceStatus::Stopped => ServicePhase::DaemonStopped,
        chimera_ipc::types::ServiceStatus::NotInstalled => ServicePhase::NotInstalled,
    }
}

/// Upstream's generation rule: a transitional or unknowable probe cannot
/// reset readiness, and only a settled false -> true starts a generation.
pub fn settled_readiness(was_ready: bool, generation: u64, phase: ServicePhase) -> (bool, u64) {
    match phase.readiness() {
        Some(true) if !was_ready => (true, generation.wrapping_add(1)),
        Some(ready) => (ready, generation),
        None => (was_ready, generation),
    }
}

/// Shared restart budget snapshot; the ServiceActor, not Tauri, owns its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceRestartPolicySnapshot {
    pub attempts: u8,
    pub exhausted: bool,
}

/// Only an explicitly stopped daemon can be restarted. An Unknown probe
/// or an already exhausted service cannot trigger an elevated command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceRestartDecision {
    Ignore,
    Restart { next_attempt: u8 },
    Exhaust,
}

pub fn service_restart_decision(
    status: chimera_ipc::types::ServiceStatus,
    attempts: u8,
    exhausted: bool,
    budget: u8,
) -> ServiceRestartDecision {
    if exhausted || status != chimera_ipc::types::ServiceStatus::Stopped {
        return ServiceRestartDecision::Ignore;
    }
    if attempts >= budget {
        ServiceRestartDecision::Exhaust
    } else {
        ServiceRestartDecision::Restart {
            next_attempt: attempts.saturating_add(1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_ipc::types::ServiceStatus;

    #[test]
    fn transitional_probes_never_invent_a_settled_state() {
        for phase in [
            ServicePhase::Probing,
            ServicePhase::Installing,
            ServicePhase::StartingDaemon,
            ServicePhase::Restarting,
            ServicePhase::Uninstalling,
            ServicePhase::Unknown,
        ] {
            assert_eq!(phase.readiness(), None, "{phase:?}");
            assert_eq!(settled_readiness(true, 7, phase), (true, 7));
            assert_eq!(settled_readiness(false, 7, phase), (false, 7));
        }
    }

    #[test]
    fn true_generation_only_advances_after_a_proven_not_ready_state() {
        assert_eq!(settled_readiness(false, 4, ServicePhase::Ready), (true, 5));
        assert_eq!(settled_readiness(true, 5, ServicePhase::Ready), (true, 5));
        assert_eq!(settled_readiness(true, 5, ServicePhase::Unknown), (true, 5));
        assert_eq!(
            settled_readiness(true, 5, ServicePhase::Exhausted),
            (false, 5)
        );
        assert_eq!(settled_readiness(false, 5, ServicePhase::Ready), (true, 6));
    }

    #[test]
    fn probe_requires_runtime_ownership_as_well_as_version_compatibility() {
        assert_eq!(
            phase_for_probe(ServiceStatus::Running, true, true),
            ServicePhase::Ready
        );
        assert_eq!(
            phase_for_probe(ServiceStatus::Running, true, false),
            ServicePhase::Incompatible
        );
        assert_eq!(
            phase_for_probe(ServiceStatus::Running, false, true),
            ServicePhase::Incompatible
        );
        assert_eq!(
            phase_for_probe(ServiceStatus::Stopped, true, false),
            ServicePhase::DaemonStopped
        );
        assert_eq!(
            phase_for_probe(ServiceStatus::NotInstalled, true, false),
            ServicePhase::NotInstalled
        );
    }

    #[test]
    fn exhausted_or_unconfirmed_daemon_never_triggers_an_automatic_restart() {
        assert_eq!(
            service_restart_decision(ServiceStatus::Running, 0, false, 3),
            ServiceRestartDecision::Ignore
        );
        assert_eq!(
            service_restart_decision(ServiceStatus::NotInstalled, 0, false, 3),
            ServiceRestartDecision::Ignore
        );
        assert_eq!(
            service_restart_decision(ServiceStatus::Stopped, 0, false, 3),
            ServiceRestartDecision::Restart { next_attempt: 1 }
        );
        assert_eq!(
            service_restart_decision(ServiceStatus::Stopped, 2, false, 3),
            ServiceRestartDecision::Restart { next_attempt: 3 }
        );
        assert_eq!(
            service_restart_decision(ServiceStatus::Stopped, 3, false, 3),
            ServiceRestartDecision::Exhaust
        );
        assert_eq!(
            service_restart_decision(ServiceStatus::Stopped, 0, true, 3),
            ServiceRestartDecision::Ignore
        );
    }
}
