use crate::utils::init::logging::ReloadSignal;
use chimera_config::application::LoggingLevel;
use chimera_core::client::effects::ports::{
    LogRotation, LoggerError, LoggerRefresher, ReloadThreadStoppedSnafu,
};
use snafu::OptionExt as _;

/// The running `tracing` subscriber, through the reload channel that
/// initializing it returned.
#[derive(Debug)]
pub struct TracingLoggerRefresher {
    reload: std::sync::mpsc::Sender<ReloadSignal>,
}

impl TracingLoggerRefresher {
    pub fn new(reload: std::sync::mpsc::Sender<ReloadSignal>) -> Self {
        Self { reload }
    }
}

impl LoggerRefresher for TracingLoggerRefresher {
    fn refresh(
        &self,
        level: Option<LoggingLevel>,
        rotation: Option<LogRotation>,
    ) -> Result<(), LoggerError> {
        self.reload
            .send(ReloadSignal::Reload(level, rotation))
            .ok()
            .context(ReloadThreadStoppedSnafu)
    }
}
