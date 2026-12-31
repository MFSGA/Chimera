//! Command error mapping independent of the desktop transport.

use crate::privacy::{
    project_clash_read_error, project_config_error, project_effects_error, project_system_dns_error,
};
use chimera_contracts::{mutation::CommitAborted, profiles::command_failure::ProfileFailure};
use chimera_contracts::{system_dns::SystemDnsError, system_proxy::OsProxyError};
use chimera_core::state::profiles::ProfilesError;
use chimera_core::{
    client::{
        ClashReadError, CoreLogReadError, ProfileSyncReadError,
        first_run::AcceptNoticeError,
        http_server::HttpServerControlError,
        local_socket::LocalSocketControlError,
        remote_access::{RemoteAuthError, SetRemoteAccessError},
    },
    state::config_error::ConfigError,
    storage::StorageOperationError,
};
use chimera_rpc_protocol::RpcValue;
use chimera_rpc_protocol::{
    ResponseVisibility, RpcError,
    types::{FirstRunCommandError, PublicFailure},
};
use chimera_runtime_values::{effects::EffectsError, runtime_error::RuntimeError};
use serde::Serialize;

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for IpcError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source.as_ref().map(|source| source.as_ref() as _)
    }
}
impl From<anyhow::Error> for IpcError {
    fn from(error: anyhow::Error) -> Self {
        Self {
            message: error.to_string(),
            detail: Some(format!("{error:?}")),
            source: Some(error),
            kind: IpcErrorKind::Unknown,
        }
    }
}

/// A failed command as the frontend receives it.
#[derive(Debug, Serialize, specta::Type)]
pub struct IpcError {
    /// The domain failure; the frontend localizes it.
    kind: IpcErrorKind,
    /// The error's own message, shown when `kind` cannot be localized.
    message: String,
    /// The original error, copied by the user for diagnosis when permitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    detail: Option<String>,
    #[serde(skip)]
    #[specta(skip)]
    source: Option<anyhow::Error>,
}

/// The domain a command failed in. A domain joins once its errors are typed.
#[derive(Debug, Serialize, specta::Type)]
#[serde(tag = "domain", content = "error", rename_all = "snake_case")]
pub enum IpcErrorKind {
    /// Not classified into a domain; only `message` describes it.
    Unknown,
    Profiles(Box<ProfileFailure>),
    Runtime(Box<RuntimeError>),
    Config(Box<ConfigError>),
    Storage(Box<StorageOperationError>),
    SystemDns(Box<SystemDnsError>),
    SystemProxy(Box<OsProxyError>),
    Effects(Box<EffectsError>),
    HttpServer(Box<HttpServerControlError>),
    LocalSocket(Box<LocalSocketControlError>),
    ClashRead(Box<ClashReadError>),
    CoreLogRead(Box<CoreLogReadError>),
    ProfileSyncRead(Box<ProfileSyncReadError>),
    FirstRun(Box<FirstRunCommandError>),
    /// Exhaustive public classification for redacted responses.
    Public(Box<PublicFailure>),
}

impl From<HttpServerControlError> for IpcErrorKind {
    fn from(error: HttpServerControlError) -> Self {
        Self::HttpServer(Box::new(error))
    }
}

impl From<LocalSocketControlError> for IpcErrorKind {
    fn from(error: LocalSocketControlError) -> Self {
        Self::LocalSocket(Box::new(error))
    }
}

impl From<ClashReadError> for IpcErrorKind {
    fn from(error: ClashReadError) -> Self {
        Self::ClashRead(Box::new(error))
    }
}

impl From<CoreLogReadError> for IpcErrorKind {
    fn from(error: CoreLogReadError) -> Self {
        Self::CoreLogRead(Box::new(error))
    }
}

impl From<ProfileSyncReadError> for IpcErrorKind {
    fn from(error: ProfileSyncReadError) -> Self {
        Self::ProfileSyncRead(Box::new(error))
    }
}

impl From<FirstRunCommandError> for IpcErrorKind {
    fn from(error: FirstRunCommandError) -> Self {
        Self::FirstRun(Box::new(error))
    }
}

impl From<AcceptNoticeError> for IpcErrorKind {
    fn from(error: AcceptNoticeError) -> Self {
        match error {
            AcceptNoticeError::StaleRevision { shown, current } => {
                FirstRunCommandError::StaleRevision { shown, current }.into()
            }
            AcceptNoticeError::Commit { .. } => Self::Unknown,
        }
    }
}

impl From<SetRemoteAccessError> for IpcErrorKind {
    fn from(error: SetRemoteAccessError) -> Self {
        match error {
            SetRemoteAccessError::Server { source } => source.into(),
            SetRemoteAccessError::LocalSocket { source } => source.into(),
            SetRemoteAccessError::Client { .. } | SetRemoteAccessError::OwnerStopped => {
                Self::Unknown
            }
        }
    }
}
impl From<EffectsError> for IpcErrorKind {
    fn from(error: EffectsError) -> Self {
        Self::Effects(Box::new(error))
    }
}

impl From<OsProxyError> for IpcErrorKind {
    fn from(error: OsProxyError) -> Self {
        Self::SystemProxy(Box::new(error))
    }
}

impl From<SystemDnsError> for IpcErrorKind {
    fn from(error: SystemDnsError) -> Self {
        Self::SystemDns(Box::new(error))
    }
}

impl From<StorageOperationError> for IpcErrorKind {
    fn from(error: StorageOperationError) -> Self {
        Self::Storage(Box::new(error))
    }
}

impl From<ConfigError> for IpcErrorKind {
    fn from(error: ConfigError) -> Self {
        Self::Config(Box::new(error))
    }
}

impl From<RuntimeError> for IpcErrorKind {
    fn from(error: RuntimeError) -> Self {
        Self::Runtime(Box::new(error))
    }
}

impl From<ProfilesError> for IpcErrorKind {
    fn from(error: ProfilesError) -> Self {
        Self::Profiles(Box::new(error.typed_failure()))
    }
}

impl<E> From<E> for IpcError
where
    E: std::fmt::Display + std::fmt::Debug,
    IpcErrorKind: From<E>,
{
    fn from(error: E) -> Self {
        Self {
            message: error.to_string(),
            source: None,
            detail: Some(format!("{error:?}")),
            kind: error.into(),
        }
    }
}

macro_rules! unknown_domain {
    ($($error:ty),* $(,)?) => {$(
        impl From<$error> for IpcErrorKind {
            fn from(_: $error) -> Self {
                Self::Unknown
            }
        }
    )*};
}

unknown_domain!(
    String,
    std::io::Error,
    serde_json::Error,
    url::ParseError,
    chimera_core::sync::SyncFailure,
    chimera_core::client::sync::Error,
    RemoteAuthError,
);

pub type Result<T = ()> = std::result::Result<T, IpcError>;

/// Error union emitted by `clear_core_logs`: rich `CoreLogError` unredacted and projected
/// public [`IpcError`] otherwise.
#[derive(Debug, Serialize, specta::Type)]
#[serde(untagged)]
pub enum CoreLogCommandError {
    CoreLog(chimera_core::logs::query::CoreLogError),
    Public(IpcError),
}

impl std::fmt::Display for CoreLogCommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CoreLog(error) => error.fmt(f),
            Self::Public(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for CoreLogCommandError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CoreLog(error) => Some(error),
            Self::Public(error) => Some(error),
        }
    }
}

impl From<chimera_core::logs::query::CoreLogError> for CoreLogCommandError {
    fn from(error: chimera_core::logs::query::CoreLogError) -> Self {
        Self::CoreLog(error)
    }
}

impl IpcError {
    pub fn unknown(error: impl std::fmt::Display + std::fmt::Debug) -> Self {
        Self {
            kind: IpcErrorKind::Unknown,
            message: error.to_string(),
            source: None,
            detail: Some(format!("{error:?}")),
        }
    }

    pub(crate) fn public(failure: PublicFailure, message: String) -> Self {
        Self {
            kind: IpcErrorKind::Public(Box::new(failure)),
            message,
            source: None,
            detail: None,
        }
    }

    pub(crate) fn public_unknown(message: impl Into<String>) -> Self {
        Self {
            kind: IpcErrorKind::Unknown,
            message: message.into(),
            source: None,
            detail: None,
        }
    }

    pub(crate) fn kind_ref(&self) -> &IpcErrorKind {
        &self.kind
    }

    pub(crate) fn message_str(&self) -> &str {
        &self.message
    }
}

#[derive(serde::Serialize)]
#[serde(tag = "domain", content = "error", rename_all = "snake_case")]
enum SourceFailure<'a> {
    Config(&'a ConfigError),
    Effects(&'a EffectsError),
}

pub fn application_error_for(
    visibility: ResponseVisibility,
    error: impl Into<anyhow::Error>,
) -> RpcError {
    let error = error.into();
    let mut result = RpcError::new(
        "application_error",
        match visibility {
            ResponseVisibility::Full => error.to_string(),
            ResponseVisibility::Public => "application command failed".into(),
        },
    );
    // Walk real source errors before encoding. No formatted diagnostics enter public values.
    for cause in error.chain() {
        if let Some(ipc) = cause.downcast_ref::<IpcError>() {
            if ipc.source.is_some() {
                continue;
            }
            match ipc.kind_ref() {
                IpcErrorKind::Runtime(runtime) => {
                    if let Some(failure) = runtime.core_failure() {
                        result.code = failure.kind.map(|kind| kind.to_string());
                        result.retryable = Some(failure.retryable);
                        result.operation_id = failure.operation_id.clone();
                    }
                }
                IpcErrorKind::Config(config) => {
                    if let ConfigError::Commit {
                        source:
                            CommitAborted::RuntimeRefused { errors, .. }
                            | CommitAborted::RuntimeFailed { errors, .. },
                        ..
                    } = config.as_ref()
                        && let Some(failure) = errors.iter().find_map(|error| error.core_failure())
                    {
                        result.code = failure.kind.map(|kind| kind.to_string());
                        result.retryable = Some(failure.retryable);
                        result.operation_id = failure.operation_id.clone();
                    }
                }
                _ => {}
            }
            result.domain_error = match visibility {
                ResponseVisibility::Full => match ipc.kind_ref() {
                    IpcErrorKind::Profiles(error) => encode(error),
                    IpcErrorKind::Runtime(error) => encode(error),
                    kind => encode(kind),
                },
                ResponseVisibility::Public => {
                    let projected = crate::privacy::project_public_ipc_error(ipc);
                    if matches!(ipc.kind_ref(), IpcErrorKind::FirstRun(_)) {
                        result.message = projected.message_str().to_owned();
                    }
                    match projected.kind_ref() {
                        IpcErrorKind::Public(failure) => encode(failure),
                        _ => None,
                    }
                }
            };
            break;
        }
        if let Some(config) = error
            .downcast_ref::<ConfigError>()
            .or_else(|| cause.downcast_ref::<ConfigError>())
        {
            if let ConfigError::Commit {
                source:
                    CommitAborted::RuntimeRefused { errors, .. }
                    | CommitAborted::RuntimeFailed { errors, .. },
                ..
            } = config
                && let Some(failure) = errors.iter().find_map(|error| error.core_failure())
            {
                result.code = failure.kind.map(|kind| kind.to_string());
                result.retryable = Some(failure.retryable);
                result.operation_id = failure.operation_id.clone();
            }
            result.domain_error = match visibility {
                ResponseVisibility::Full => encode(SourceFailure::Config(config)),
                ResponseVisibility::Public => {
                    let safe = project_config_error(config);
                    encode(PublicFailure::Config(safe))
                }
            };
            break;
        }
        if let Some(effects) = cause.downcast_ref::<EffectsError>() {
            result.domain_error = match visibility {
                ResponseVisibility::Full => encode(SourceFailure::Effects(effects)),
                ResponseVisibility::Public => {
                    encode(PublicFailure::Effects(project_effects_error(effects)))
                }
            };
            break;
        }
        if let Some(runtime) = cause.downcast_ref::<RuntimeError>() {
            if let Some(failure) = runtime.core_failure() {
                result.code = failure.kind.map(|kind| kind.to_string());
                result.retryable = Some(failure.retryable);
                result.operation_id = failure.operation_id.clone();
            }
            if visibility == ResponseVisibility::Public {
                result.domain_error = encode(PublicFailure::Runtime(
                    crate::privacy::project_runtime_error(runtime),
                ));
            } else {
                result.domain_error = encode(runtime);
            }
            break;
        }
        if let Some(profile) = cause.downcast_ref::<ProfilesError>() {
            let failure = profile.typed_failure();
            result.domain_error = if visibility == ResponseVisibility::Public {
                encode(PublicFailure::Profiles(
                    crate::privacy::project_profile_failure(&failure),
                ))
            } else {
                encode(failure)
            };
            break;
        }
        if let Some(clash) = cause.downcast_ref::<ClashReadError>() {
            if visibility == ResponseVisibility::Public {
                result.domain_error =
                    encode(PublicFailure::ClashRead(project_clash_read_error(clash)));
            }
            break;
        }
        if let Some(sync) = cause.downcast_ref::<ProfileSyncReadError>() {
            return application_error_for(visibility, IpcError::from(*sync));
        }
        if let Some(log) = cause.downcast_ref::<chimera_core::logs::query::CoreLogError>() {
            result.domain_error = match visibility {
                ResponseVisibility::Public => encode(PublicFailure::CoreLogRead(
                    crate::privacy::project_core_log_error(log),
                )),
                ResponseVisibility::Full => encode(log),
            };
            break;
        }
        if let Some(log) = cause.downcast_ref::<CoreLogReadError>() {
            return application_error_for(visibility, IpcError::from(*log));
        }
        if let Some(dns) = cause.downcast_ref::<SystemDnsError>() {
            if visibility == ResponseVisibility::Public {
                result.domain_error =
                    encode(PublicFailure::SystemDns(project_system_dns_error(dns)));
            }
            break;
        }
    }
    result
}

fn encode(value: impl serde::Serialize) -> Option<Box<RpcValue>> {
    serde_json::to_value(value)
        .ok()
        .map(|value| Box::new(RpcValue(value)))
}

#[cfg(test)]
mod tests {
    use chimera_core::{client::CoreLogReadError, logs::query::CoreLogError};
    use chimera_rpc_protocol::ResponseVisibility;
    use serde_json::json;

    use super::application_error_for;

    #[test]
    fn configuration_conflict_keeps_evidence_only_for_full_clients() {
        let conflict = || super::ConfigError::VersionConflict {
            domain: chimera_contracts::mutation::ConfigDomain::Application,
            expected: 4,
            actual: 5,
            candidate_snapshot_id: Some(
                chimera_runtime_values::candidate::CandidateSnapshotId::parse(
                    "checkedcandidate00001",
                )
                .unwrap(),
            ),
        };
        let full = application_error_for(ResponseVisibility::Full, conflict())
            .domain_error
            .unwrap()
            .0;
        assert_eq!(full["domain"], "config");
        assert_eq!(full["error"]["expected"], 4);
        assert_eq!(full["error"]["actual"], 5);
        assert_eq!(
            full["error"]["candidate_snapshot_id"],
            "checkedcandidate00001"
        );
        let public = application_error_for(ResponseVisibility::Public, conflict())
            .domain_error
            .unwrap()
            .0;
        let expected = chimera_rpc_protocol::types::PublicFailure::Config(
            chimera_rpc_protocol::types::PublicConfigError::VersionConflict,
        );
        for (visibility, expected_payload) in [
            (ResponseVisibility::Public, &public),
            (ResponseVisibility::Full, &full),
        ] {
            let wrapped = super::IpcError::from(conflict());
            let projected = application_error_for(visibility, wrapped);
            assert_eq!(&projected.domain_error.unwrap().0, expected_payload);
        }
        assert_eq!(public, serde_json::to_value(expected).unwrap());
    }
    #[test]
    fn public_sync_summary_failures_carry_only_the_reason() {
        use chimera_core::client::ProfileSyncReadError as E;
        for (reason, kind) in [
            (E::UnknownProfile, "unknown_profile"),
            (E::NotRemote, "not_remote"),
            (E::InvalidCursor, "invalid_cursor"),
            (E::Unavailable, "unavailable"),
        ] {
            let full = application_error_for(ResponseVisibility::Full, reason);
            let typed: chimera_rpc_protocol::types::IpcErrorKind =
                serde_json::from_value(full.domain_error.unwrap().0).unwrap();
            let chimera_rpc_protocol::types::IpcErrorKind::ProfileSyncRead(read) = typed else {
                panic!("full clients require a profile sync reason");
            };
            assert_eq!(serde_json::to_value(read).unwrap(), json!({"kind": kind}));
            let error = anyhow::Error::new(reason).context("private-journal-sentinel");
            let failure = application_error_for(ResponseVisibility::Public, error);
            assert_eq!(failure.message, "application command failed");
            assert_eq!(
                failure.domain_error.as_deref().unwrap().0,
                json!({"domain": "profile_sync_read", "error": {"kind": kind}}),
            );
            assert!(
                !serde_json::to_string(&failure)
                    .unwrap()
                    .contains("sentinel")
            );
        }
    }

    #[test]
    fn public_log_failures_match_for_full_queries_and_summaries_without_storage_details() {
        for (error, kind) in [
            (
                CoreLogError::Unavailable("/private/store-sentinel.redb".into()),
                "unavailable",
            ),
            (CoreLogError::InvalidRequest, "invalid_request"),
            (CoreLogError::CursorExpired, "cursor_expired"),
            (CoreLogError::RecordGone, "record_gone"),
            (CoreLogError::TooLarge, "too_large"),
        ] {
            let summary = CoreLogReadError::from(&error);
            let restored = CoreLogError::from(summary);
            assert!(!restored.to_string().contains("sentinel"));
            for failure in [
                application_error_for(ResponseVisibility::Public, error),
                application_error_for(ResponseVisibility::Public, summary),
                application_error_for(ResponseVisibility::Public, restored),
            ] {
                assert_eq!(failure.message, "application command failed");
                assert_eq!(
                    failure.domain_error.as_deref().unwrap().0,
                    json!({"domain": "core_log_read", "error": {"kind": kind}}),
                );
            }
        }
    }

    #[test]
    fn storage_failure_keeps_path_only_for_full_clients() {
        let failure = || {
            super::IpcError::from(super::StorageOperationError::InspectDatabase {
                path: "private-path-sentinel".into(),
                source: std::io::Error::other("io-sentinel"),
            })
        };
        let public = application_error_for(ResponseVisibility::Public, failure());
        assert_eq!(
            public.domain_error.as_ref().unwrap().0,
            json!({"domain":"storage","error":{"kind":"inspect_database"}})
        );
        assert!(!serde_json::to_string(&public).unwrap().contains("sentinel"));
        let full = application_error_for(ResponseVisibility::Full, failure());
        assert_eq!(
            full.domain_error.unwrap().0["error"]["path"],
            "private-path-sentinel"
        );
    }
    #[test]
    fn stale_notice_revision_is_actionable_without_internal_diagnostics() {
        use chimera_config::application::NoticeRevision;
        for visibility in [ResponseVisibility::Public, ResponseVisibility::Full] {
            let error = super::IpcError::from(super::AcceptNoticeError::StaleRevision {
                shown: NoticeRevision(1),
                current: NoticeRevision(2),
            });
            let result = application_error_for(visibility, error);
            assert_eq!(
                result.domain_error.unwrap().0,
                json!({"domain":"first_run","error":{"kind":"stale_revision","shown":1,"current":2}})
            );
        }
    }
}
