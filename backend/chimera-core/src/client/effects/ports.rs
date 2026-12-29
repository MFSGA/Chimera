//! The single dispatch seam between the facade and the owners of each effect.
//!
//! One trait, not one per effect: the facade holds a single dependency and the
//! fan-out to actor clients and adapters stays inside the executor. There is no
//! lookup API here, so this is not a service locator.

use chimera_config::{application::LoggingLevel, profile::ProfileId};
use chimera_runtime_values::configuration::EffectFailureCode;
use snafu::Snafu;

#[cfg(any(test, feature = "test-support"))]
use super::status::EffectHealth;
use super::{
    plan::ApplicationEffectPlan,
    status::{EffectRevision, EffectStatus},
};

/// Why the running logger could not be reconfigured.
#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum LoggerError {
    #[snafu(display("the logger reload thread has stopped"))]
    ReloadThreadStopped,
}

impl LoggerError {
    pub fn code(&self) -> EffectFailureCode {
        EffectFailureCode::LoggerRefreshFailed
    }
}

/// How the log file is split and how many of its files are kept. The two
/// limits change together because the file writer is rebuilt from both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogRotation {
    pub max_files: usize,
    /// Split the current file once it exceeds this many MiB.
    pub max_file_size: u64,
}

/// Reconfigures the running logger.
///
/// The two `Option`s are the shape the underlying reload signal already has:
/// `None` means "leave this half alone". The plan always carries both, but the
/// port keeps the signal's own vocabulary so the adapter stays a pass-through.
#[cfg_attr(any(test, feature = "test-support"), mockall::automock)]
pub trait LoggerRefresher: Send + Sync + 'static {
    fn refresh(
        &self,
        level: Option<LoggingLevel>,
        rotation: Option<LogRotation>,
    ) -> Result<(), LoggerError>;
}

#[cfg_attr(any(test, feature = "test-support"), mockall::automock)]
#[async_trait::async_trait]
pub trait ApplicationEffectsPort: Send + Sync + 'static {
    /// Applies the plan in its own order and reports one status per effect.
    ///
    /// Infallible by design: the configuration is already committed, so a
    /// failure has to surface as health rather than as an error that would
    /// suggest nothing was written. Each owner compares `revision` against what
    /// it last applied and reports `Superseded` for anything older.
    async fn apply(
        &self,
        revision: EffectRevision,
        plan: ApplicationEffectPlan,
    ) -> Vec<EffectStatus>;

    /// Shutdown path for owners that still need an explicit request, such as
    /// releasing registered shortcuts. The system proxy actor restores itself
    /// when the app shutdown token is cancelled, before the task tracker drains.
    async fn shutdown(&self) -> Vec<EffectStatus>;
}

/// Executes only presentation items, in plan order, with one status per item.
///
/// The application executor delegates each item at its original position among
/// shared effects. Failures are reported as health because configuration is
/// already committed; the supplied revision is preserved in every result.
#[cfg_attr(any(test, feature = "test-support"), mockall::automock)]
#[async_trait::async_trait]
pub trait PresentationEffectsPort: Send + Sync + 'static {
    /// `plan` contains only locale, hotkey, widget, widget-logo and tray effects.
    async fn apply(
        &self,
        revision: EffectRevision,
        plan: ApplicationEffectPlan,
    ) -> Vec<EffectStatus>;

    /// Release desktop registrations before the owning actors stop.
    async fn shutdown(&self) -> Vec<EffectStatus>;
}

/// Accepts every plan and changes nothing. The composition root now assembles
/// a real executor, so this is only for tests that care about the pipeline
/// rather than about any particular effect.
#[cfg(any(test, feature = "test-support"))]
#[derive(Debug, Default)]
pub struct NoopApplicationEffects;

#[cfg(any(test, feature = "test-support"))]
#[async_trait::async_trait]
impl ApplicationEffectsPort for NoopApplicationEffects {
    async fn apply(
        &self,
        revision: EffectRevision,
        plan: ApplicationEffectPlan,
    ) -> Vec<EffectStatus> {
        plan.effects()
            .iter()
            .map(|effect| EffectStatus {
                kind: effect.kind(),
                desired_revision: revision,
                applied_revision: revision,
                health: EffectHealth::Healthy,
            })
            .collect()
    }

    async fn shutdown(&self) -> Vec<EffectStatus> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::effects::{plan::ApplicationEffectInputs, status::degradation_of};
    use chimera_config::{application::ChimeraAppConfig, clash::config::ClashConfig};

    #[tokio::test]
    async fn noop_port_reports_healthy_for_every_effect() {
        let inputs = ApplicationEffectInputs::project(
            &ChimeraAppConfig::default(),
            &ClashConfig::default(),
            None,
        );
        let plan = ApplicationEffectPlan::full(&inputs);
        let revision = EffectRevision::new(3);

        let statuses = NoopApplicationEffects.apply(revision, plan.clone()).await;

        assert_eq!(statuses.len(), plan.effects().len());
        for (status, effect) in statuses.iter().zip(plan.effects()) {
            assert_eq!(status.kind, effect.kind());
            assert_eq!(status.desired_revision, revision);
            assert_eq!(status.applied_revision, revision);
            assert_eq!(status.health, EffectHealth::Healthy);
        }
        assert!(
            statuses
                .iter()
                .all(|status| degradation_of(status).is_none()),
            "a no-op port never degrades"
        );
        assert!(NoopApplicationEffects.shutdown().await.is_empty());
    }
}

/// Post-commit notification only: never a source-transaction vote.
pub trait CommitNotifications: Send + Sync + 'static {
    fn application_committed(
        &self,
        fields: super::plan::ApplicationEffectFields,
        requested: Vec<super::plan::EffectKind>,
    );

    fn clash_committed(&self, fields: super::plan::ClashEffectFields);

    fn profiles_committed(&self, files: Vec<ProfileId>);

    fn runtime_bound(
        &self,
        ports: Option<chimera_config::runtime::executor::ResolvedPortBindings>,
        refresh: bool,
    );

    fn publish_full(&self, ports: Option<chimera_config::runtime::executor::ResolvedPortBindings>);
}

/// The same post-commit notification reaches the effects owner and the UI.
impl<A: CommitNotifications, B: CommitNotifications> CommitNotifications for (A, B) {
    fn application_committed(
        &self,
        fields: super::plan::ApplicationEffectFields,
        requested: Vec<super::plan::EffectKind>,
    ) {
        self.0
            .application_committed(fields.clone(), requested.clone());
        self.1.application_committed(fields, requested);
    }

    fn clash_committed(&self, fields: super::plan::ClashEffectFields) {
        self.0.clash_committed(fields.clone());
        self.1.clash_committed(fields);
    }

    fn profiles_committed(&self, files: Vec<ProfileId>) {
        self.0.profiles_committed(files.clone());
        self.1.profiles_committed(files);
    }

    fn runtime_bound(
        &self,
        ports: Option<chimera_config::runtime::executor::ResolvedPortBindings>,
        refresh: bool,
    ) {
        self.0.runtime_bound(ports.clone(), refresh);
        self.1.runtime_bound(ports, refresh);
    }

    fn publish_full(&self, ports: Option<chimera_config::runtime::executor::ResolvedPortBindings>) {
        self.0.publish_full(ports.clone());
        self.1.publish_full(ports);
    }
}

pub struct NoopCommitNotifications;
impl CommitNotifications for NoopCommitNotifications {
    fn application_committed(
        &self,
        _: super::plan::ApplicationEffectFields,
        _: Vec<super::plan::EffectKind>,
    ) {
    }

    fn clash_committed(&self, _: super::plan::ClashEffectFields) {}

    fn profiles_committed(&self, _: Vec<ProfileId>) {}

    fn runtime_bound(
        &self,
        _: Option<chimera_config::runtime::executor::ResolvedPortBindings>,
        _: bool,
    ) {
    }

    fn publish_full(&self, _: Option<chimera_config::runtime::executor::ResolvedPortBindings>) {}
}
