//! Failures before a remote-access commit. Listener faults after commit are degradations.
use super::{HttpServerControlError, LocalSocketControlError};
use snafu::Snafu;
#[derive(Debug, Snafu)]
pub enum SetRemoteAccessError {
    #[snafu(context(false), display("the HTTP server cannot be changed"))]
    Server { source: HttpServerControlError },
    #[snafu(context(false), display("the local socket cannot be changed"))]
    LocalSocket { source: LocalSocketControlError },
    #[snafu(display("the remote access settings were not committed"))]
    Client { source: anyhow::Error },
    #[snafu(display("the remote access owner is stopped"))]
    OwnerStopped,
}
