//! Typed error boundary. Unknown failures remain redacted rather than guessing a source.
use chimera_contracts::{runtime_error::RuntimeError, system_dns::SystemDnsError};
use chimera_core::{client::clash_api::ClashReadError, state::profiles::ProfilesError};
use chimera_rpc_protocol::{
    ResponseVisibility, RpcError, RpcValue,
    types::{PublicClashReadError, PublicFailure, PublicSystemDnsError},
};

use crate::privacy::project_runtime_error;
use chimera_contracts::mutation::CommitAborted;
use chimera_core::state::config_error::ConfigError;
use chimera_rpc_protocol::types::{
    PublicCommitAborted, PublicCommitAbortedKind, PublicConfigError, PublicEffectsError,
};
use chimera_runtime_values::effects::EffectsError;

#[derive(serde::Serialize)]
#[serde(tag = "domain", content = "error", rename_all = "snake_case")]
enum SourceFailure<'a> {
    Config(&'a ConfigError),
    Effects(&'a EffectsError),
}

fn project_commit_aborted(commit: &CommitAborted) -> PublicCommitAborted {
    match commit {
        CommitAborted::WriteConfig { .. } => PublicCommitAborted {
            kind: PublicCommitAbortedKind::WriteConfig,
            runtime_causes: Vec::new(),
        },
        CommitAborted::RecoverAfterWriteFailure { .. } => PublicCommitAborted {
            kind: PublicCommitAbortedKind::RecoverAfterWriteFailure,
            runtime_causes: Vec::new(),
        },
        CommitAborted::RuntimeRefused { errors, .. } => PublicCommitAborted {
            kind: PublicCommitAbortedKind::RuntimeRefused,
            runtime_causes: errors.iter().map(|e| project_runtime_error(e)).collect(),
        },
        CommitAborted::RuntimeFailed { errors, .. } => PublicCommitAborted {
            kind: PublicCommitAbortedKind::RuntimeFailed,
            runtime_causes: errors.iter().map(|e| project_runtime_error(e)).collect(),
        },
    }
}
fn project_effects_error(error: &EffectsError) -> PublicEffectsError {
    match error {
        EffectsError::EffectsStopped => PublicEffectsError::EffectsStopped,
    }
}
/// The shared handler keeps the source until the registry knows the caller's
/// visibility. Only the projected RpcError appears on the wire.
#[derive(Debug)]
pub struct IpcError(anyhow::Error);

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for IpcError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.0.as_ref())
    }
}

impl specta::Type for IpcError {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        RpcError::definition(types)
    }
}

macro_rules! command_errors {
    ($($error:ty),* $(,)?) => {$(
        impl From<$error> for IpcError {
            fn from(error: $error) -> Self {
                Self(error.into())
            }
        }
    )*};
}
command_errors!(
    chimera_core::client::first_run::AcceptNoticeError,
    anyhow::Error,
    ClashReadError,
    ConfigError,
    chimera_core::storage::StorageOperationError,
    chimera_core::client::ProfileSyncReadError,
    chimera_core::client::CoreLogReadError,
    RuntimeError,
    chimera_core::client::http_server::HttpServerControlError,
    url::ParseError,
    chimera_core::client::sync::Error,
    chimera_core::client::remote_access::RemoteAuthError,
    chimera_core::sync::SyncFailure,
    chimera_core::client::remote_access::SetRemoteAccessError,
    chimera_core::client::local_socket::LocalSocketControlError,
);

pub type Result<T = ()> = std::result::Result<T, IpcError>;

pub fn application_error_for(
    visibility: ResponseVisibility,
    error: impl Into<anyhow::Error>,
) -> RpcError {
    let error = error
        .into()
        .downcast::<IpcError>()
        .map(|error| error.0)
        .unwrap_or_else(|error| error);
    let mut result = RpcError::new(
        "application_error",
        match visibility {
            ResponseVisibility::Full => error.to_string(),
            ResponseVisibility::Public => "application command failed".into(),
        },
    );
    // Walk real source errors before encoding. No formatted diagnostics enter public values.
    for cause in error.chain() {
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
                    let safe = match config {
                        ConfigError::VersionConflict { .. } => PublicConfigError::VersionConflict,
                        ConfigError::Commit { source, .. } => PublicConfigError::Commit {
                            source: project_commit_aborted(source),
                        },
                        _ => break,
                    };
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
        if let Some(sync) = cause.downcast_ref::<chimera_core::client::ProfileSyncReadError>() {
            use chimera_core::client::ProfileSyncReadError as E;
            result.domain_error = match visibility {
                ResponseVisibility::Public => {
                    use chimera_rpc_protocol::types::PublicProfileSyncReadError as P;
                    let projected = match sync {
                        E::UnknownProfile => P::UnknownProfile,
                        E::NotRemote => P::NotRemote,
                        E::InvalidCursor => P::InvalidCursor,
                        E::Unavailable => P::Unavailable,
                    };
                    encode(PublicFailure::ProfileSyncRead(projected))
                }
                ResponseVisibility::Full => {
                    use chimera_rpc_protocol::types::{IpcErrorKind, ProfileSyncReadError};
                    let reason = match sync {
                        E::UnknownProfile => ProfileSyncReadError::UnknownProfile,
                        E::NotRemote => ProfileSyncReadError::NotRemote,
                        E::InvalidCursor => ProfileSyncReadError::InvalidCursor,
                        E::Unavailable => ProfileSyncReadError::Unavailable,
                    };
                    encode(IpcErrorKind::ProfileSyncRead(Box::new(reason)))
                }
            };
            break;
        }
        if let Some(log) = cause
            .downcast_ref::<chimera_core::client::CoreLogReadError>()
            .copied()
            .or_else(|| {
                cause
                    .downcast_ref::<chimera_core::logs::query::CoreLogError>()
                    .map(Into::into)
            })
        {
            use chimera_core::client::CoreLogReadError as E;
            use chimera_rpc_protocol::types::PublicCoreLogReadError as P;
            let projected = match log {
                E::InvalidRequest => P::InvalidRequest,
                E::CursorExpired => P::CursorExpired,
                E::RecordGone => P::RecordGone,
                E::TooLarge => P::TooLarge,
                E::Unavailable => P::Unavailable,
            };
            if visibility == ResponseVisibility::Public {
                result.domain_error = encode(PublicFailure::CoreLogRead(projected));
            }
            break;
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

fn project_clash_read_error(error: &ClashReadError) -> PublicClashReadError {
    match error {
        ClashReadError::SettingsUnavailable => PublicClashReadError::SettingsUnavailable,
        ClashReadError::ProxiesUnavailable => PublicClashReadError::ProxiesUnavailable,
        ClashReadError::UnknownProxy => PublicClashReadError::ProxiesUnavailable,
        ClashReadError::UnknownGroup => PublicClashReadError::UnknownGroup,
        ClashReadError::DelayTestFailed => PublicClashReadError::DelayTestFailed,
        ClashReadError::VersionUnavailable => PublicClashReadError::VersionUnavailable,
        ClashReadError::RulesUnavailable => PublicClashReadError::RulesUnavailable,
        ClashReadError::RuleProvidersUnavailable => PublicClashReadError::RuleProvidersUnavailable,
        ClashReadError::ProxyProvidersUnavailable => {
            PublicClashReadError::ProxyProvidersUnavailable
        }
        ClashReadError::StreamsUnavailable => PublicClashReadError::StreamsUnavailable,
    }
}

fn project_system_dns_error(error: &SystemDnsError) -> PublicSystemDnsError {
    match error {
        SystemDnsError::AuthorizeDnsFlush { .. } => PublicSystemDnsError::AuthorizeDnsFlush,
        SystemDnsError::RunFlushCommand { .. } => PublicSystemDnsError::RunFlushCommand,
        SystemDnsError::FlushRejected { code, .. } => {
            PublicSystemDnsError::FlushRejected { exit_code: *code }
        }
        SystemDnsError::Unsupported => PublicSystemDnsError::Unsupported,
    }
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
            super::PublicConfigError::VersionConflict,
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
}
