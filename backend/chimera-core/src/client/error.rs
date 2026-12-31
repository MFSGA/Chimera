/// Why a Clash read or probe has no result, in a redacted response.
///
/// The messages are fixed and carry no source: the core's response, the request it failed on and
/// the private URLs behind a probe stay out of the error, and the raw diagnostics stay on the
/// protected full queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, serde::Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClashReadError {
    #[error("the Clash core settings are unavailable")]
    SettingsUnavailable,
    #[error("the proxies are unavailable")]
    ProxiesUnavailable,
    #[error("the proxy group does not exist")]
    UnknownGroup,
    #[error("the proxy node does not exist")]
    UnknownProxy,
    #[error("the delay test could not be completed")]
    DelayTestFailed,
    #[error("the Clash core version is unavailable")]
    VersionUnavailable,
    #[error("the rules are unavailable")]
    RulesUnavailable,
    #[error("the rule providers are unavailable")]
    RuleProvidersUnavailable,
    #[error("the proxy providers are unavailable")]
    ProxyProvidersUnavailable,
    #[error("the Clash streams are unavailable")]
    StreamsUnavailable,
}

/// Why a core log query has no result, in a redacted response.
///
/// The messages are fixed and carry no source: backend store paths and storage errors stay out of
/// the error, and their diagnostics stay on the protected full queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, serde::Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoreLogReadError {
    #[error("invalid core log request")]
    InvalidRequest,
    #[error("the log cursor has expired")]
    CursorExpired,
    #[error("the log record is no longer available")]
    RecordGone,
    #[error("the log record exceeds the storage limit")]
    TooLarge,
    #[error("core log storage is unavailable")]
    Unavailable,
}

impl From<&chimera_observers::logs::CoreLogError> for CoreLogReadError {
    fn from(error: &chimera_observers::logs::CoreLogError) -> Self {
        match error {
            chimera_observers::logs::CoreLogError::InvalidRequest => Self::InvalidRequest,
            chimera_observers::logs::CoreLogError::CursorExpired => Self::CursorExpired,
            chimera_observers::logs::CoreLogError::RecordGone => Self::RecordGone,
            chimera_observers::logs::CoreLogError::TooLarge => Self::TooLarge,
            chimera_observers::logs::CoreLogError::Unavailable(_) => Self::Unavailable,
        }
    }
}

impl From<chimera_observers::logs::CoreLogError> for CoreLogReadError {
    fn from(error: chimera_observers::logs::CoreLogError) -> Self {
        Self::from(&error)
    }
}

// The existing desktop and local wire types still carry CoreLogError. An
// unavailable summary never restores the observer's private storage message.
impl From<CoreLogReadError> for chimera_observers::logs::CoreLogError {
    fn from(error: CoreLogReadError) -> Self {
        match error {
            CoreLogReadError::InvalidRequest => Self::InvalidRequest,
            CoreLogReadError::CursorExpired => Self::CursorExpired,
            CoreLogReadError::RecordGone => Self::RecordGone,
            CoreLogReadError::TooLarge => Self::TooLarge,
            CoreLogReadError::Unavailable => {
                Self::Unavailable("core log storage unavailable".into())
            }
        }
    }
}

/// Why a profile's sync status or run history has no result, in a redacted response.
///
/// The messages are fixed and carry no source: the journal, the scheduler and the adapters stay
/// out of the error, and their diagnostics stay on the protected full queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, serde::Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProfileSyncReadError {
    #[error("the profile does not exist")]
    UnknownProfile,
    #[error("the profile has no remote source to sync")]
    NotRemote,
    #[error("the run history cursor is invalid")]
    InvalidCursor,
    #[error("the sync status is unavailable")]
    Unavailable,
}
