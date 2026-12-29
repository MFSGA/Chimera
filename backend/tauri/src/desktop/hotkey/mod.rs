//! Global shortcuts, owned by one actor behind a typed client.
//!
//! Callers never see a `ractor::ActorRef`: they hand a revision and the desired
//! bindings in and get one [`EffectStatus`] back. The actor never calls the
//! facade either: a pressed shortcut travels out through a channel and back in
//! through `ChimeraClient::dispatch_hotkey_action`, so the two never form a
//! cycle. Every accelerator is handed back to the OS on application shutdown.

mod actor;
pub(crate) mod error;
pub mod ports;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use chimera_core::client::{
    effects::status::{EffectHealth, EffectRevision, EffectStatus},
    hotkey::ports::HotkeyBindings,
};
use chimera_runtime_values::{configuration::EffectKind, hotkey::HotkeyAction};
use ractor::{Actor, ActorRef, rpc::CallResult};
use tokio_util::task::TaskTracker;

use self::{
    actor::{HotkeyActor, Message},
    error::HotkeyEffectError,
};

pub use self::actor::Args as HotkeyArgs;

// The existing effects API promises a bounded reply even if a live event loop stalls.
const HOTKEY_RPC_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Debug, snafu::Snafu)]
pub enum Error {
    #[snafu(display("failed to spawn actor"))]
    SpawnActor { source: ractor::SpawnErr },
}

/// The actor's private state, observable for tests and diagnostics. The effect
/// protocol itself travels as [`EffectStatus`].
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone)]
pub struct HotkeyStatus {
    pub applied_revision: EffectRevision,
    pub health: EffectHealth,
    /// Accelerators the OS confirmed, and what each one runs.
    pub registered: BTreeMap<String, HotkeyAction>,
}

#[derive(Clone)]
pub struct HotkeyClient {
    actor: ActorRef<Message>,
    shutdown: tokio_util::sync::CancellationToken,
    released: tokio::sync::watch::Receiver<Option<EffectStatus>>,
}

impl HotkeyClient {
    /// The actor hands every accelerator back to the OS once `args.shutdown`
    /// is cancelled, and `tasks` waits for that.
    pub async fn spawn(
        mut args: HotkeyArgs,
        tasks: &TaskTracker,
    ) -> std::result::Result<Self, Error> {
        // Explicit effects shutdown must not cancel another setup owner.
        let shutdown = args.shutdown.child_token();
        args.shutdown = shutdown.clone();
        let (released, result) = tokio::sync::watch::channel(None);
        let (actor, _handle) = Actor::spawn(None, HotkeyActor { released }, args)
            .await
            .map_err(|source| Error::SpawnActor { source })?;
        chimera_owner_support::shutdown::drain_on_shutdown(
            tasks,
            shutdown.clone(),
            actor.get_cell(),
        );
        Ok(Self {
            actor,
            shutdown,
            released: result,
        })
    }

    pub async fn reconcile(
        &self,
        revision: EffectRevision,
        desired: HotkeyBindings,
    ) -> EffectStatus {
        match self
            .actor
            .call(
                |reply| Message::Reconcile {
                    revision,
                    desired,
                    reply,
                },
                Some(HOTKEY_RPC_TIMEOUT),
            )
            .await
        {
            Ok(CallResult::Success(status)) => status,
            Ok(CallResult::Timeout) => timed_out(revision),
            other => {
                tracing::warn!(
                    revision = revision.get(),
                    "the hotkey actor stopped before answering: {other:?}"
                );
                EffectStatus {
                    kind: EffectKind::Hotkeys,
                    desired_revision: revision,
                    applied_revision: EffectRevision::default(),
                    health: if self.shutdown.is_cancelled() {
                        HotkeyEffectError::ShutDown.health()
                    } else {
                        stopped_health()
                    },
                }
            }
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub async fn status(&self) -> HotkeyStatus {
        match self
            .actor
            .call(Message::Status, Some(HOTKEY_RPC_TIMEOUT))
            .await
        {
            Ok(CallResult::Timeout) => HotkeyStatus {
                applied_revision: EffectRevision::default(),
                health: timeout_health(),
                registered: BTreeMap::new(),
            },
            Ok(CallResult::Success(status)) => status,
            other => {
                tracing::warn!("the hotkey actor did not report its status: {other:?}");
                HotkeyStatus {
                    applied_revision: EffectRevision::default(),
                    health: stopped_health(),
                    registered: BTreeMap::new(),
                }
            }
        }
    }

    /// The effects owner and the setup drain must observe the same release.
    /// Only `post_stop` speaks to the registrar, even on a partial startup.
    pub async fn unregister_all(&self) -> EffectStatus {
        let mut released = self.released.clone();
        self.shutdown.cancel();
        match tokio::time::timeout(HOTKEY_RPC_TIMEOUT, released.wait_for(Option::is_some)).await {
            Ok(Ok(result)) => result.as_ref().expect("waited for the release").clone(),
            Ok(Err(_)) => EffectStatus {
                kind: EffectKind::Hotkeys,
                desired_revision: EffectRevision::default(),
                applied_revision: EffectRevision::default(),
                health: stopped_health(),
            },
            Err(_) => timed_out(EffectRevision::default()),
        }
    }
}

fn timed_out(revision: EffectRevision) -> EffectStatus {
    EffectStatus {
        kind: EffectKind::Hotkeys,
        desired_revision: revision,
        applied_revision: EffectRevision::default(),
        health: timeout_health(),
    }
}

fn timeout_health() -> EffectHealth {
    EffectHealth::Degraded {
        code: "hotkey_timeout",
        message: "the hotkey actor did not answer within its bound".to_owned(),
        retryable: true,
    }
}

/// Not retryable: an actor that is gone never answers a retry either.
fn stopped_health() -> EffectHealth {
    HotkeyEffectError::Stopped.health()
}
