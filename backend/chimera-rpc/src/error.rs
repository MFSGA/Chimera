//! Typed error boundary. Unknown failures remain redacted rather than guessing a source.
use chimera_contracts::{runtime_error::RuntimeError, system_dns::SystemDnsError};
use chimera_core::{client::clash_api::ClashReadError, state::profiles::ProfilesError};
use chimera_rpc_protocol::{
    ResponseVisibility, RpcError, RpcTarget, RpcValue,
    types::{PublicClashReadError, PublicFailure, PublicSystemDnsError},
};

pub fn application_error_for(
    visibility: ResponseVisibility,
    error: impl Into<anyhow::Error>,
) -> RpcError {
    // Unscoped adapters cannot assume a desktop caller.
    project_error(visibility, false, error.into())
}

pub fn application_error_for_target(
    visibility: ResponseVisibility,
    target: RpcTarget,
    error: impl Into<anyhow::Error>,
) -> RpcError {
    project_error(visibility, target == RpcTarget::Desktop, error.into())
}

fn project_error(visibility: ResponseVisibility, desktop: bool, error: anyhow::Error) -> RpcError {
    // A rejected build may carry raw step logs even when retention failed.
    // Never infer desktop ownership from a Full resource grant.
    let visibility =
        if !desktop
            && (chimera_core::client::candidate_snapshot_id(&error).is_some()
                || error.chain().any(|cause| {
                    cause.is::<chimera_core::state::config_error::ConfigError>() ||
            cause.is::<chimera_core::client::reconciler::check_record::RuntimeCheckFailure>() ||
            matches!(runtime_cause(cause), Some(RuntimeError::BuildRuntime { .. }))
                }))
        {
            ResponseVisibility::Public
        } else {
            visibility
        };
    let mut result = RpcError::new(
        "application_error",
        match visibility {
            ResponseVisibility::Full => error.to_string(),
            ResponseVisibility::Public => "application command failed".into(),
        },
    );
    // Walk real source errors before encoding. No formatted diagnostics enter public values.
    for cause in error.chain() {
        if visibility == ResponseVisibility::Full
            && let Some(config) =
                cause.downcast_ref::<chimera_core::state::config_error::ConfigError>()
        {
            result.domain_error = encode(config);
            break;
        }
        if let Some(runtime) = error
            .downcast_ref::<std::sync::Arc<RuntimeError>>()
            .map(AsRef::as_ref)
            .filter(|runtime| runtime.candidate_snapshot_id().is_some())
            .or_else(|| runtime_cause(cause))
        {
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
        if let Some(check) = cause
            .downcast_ref::<chimera_core::client::reconciler::check_record::RuntimeCheckFailure>(
        ) {
            let runtime = check.runtime_error();
            result.domain_error = if visibility == ResponseVisibility::Public {
                encode(PublicFailure::Runtime(
                    crate::privacy::project_runtime_error(&runtime),
                ))
            } else {
                encode(runtime)
            };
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
        if let Some(log) = cause.downcast_ref::<chimera_core::logs::query::CoreLogError>() {
            use chimera_core::logs::query::CoreLogError as E;
            use chimera_rpc_protocol::types::PublicCoreLogReadError as P;
            let projected = match log {
                E::InvalidRequest => P::InvalidRequest,
                E::CursorExpired => P::CursorExpired,
                E::RecordGone => P::RecordGone,
                E::TooLarge => P::TooLarge,
                E::Unavailable(_) => P::Unavailable,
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

fn runtime_cause<'a>(cause: &'a (dyn std::error::Error + 'static)) -> Option<&'a RuntimeError> {
    cause.downcast_ref::<RuntimeError>().or_else(|| {
        cause
            .downcast_ref::<std::sync::Arc<RuntimeError>>()
            .map(AsRef::as_ref)
    })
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
mod candidate_tests {
    use super::*;
    use chimera_contracts::{
        candidate::CandidateSnapshotId,
        mutation::{CommitAborted, ConfigDomain},
    };
    use chimera_core::state::config_error::ConfigError;
    use std::sync::Arc;

    #[test]
    fn only_the_desktop_error_can_name_a_kept_build_even_through_a_source() {
        let id = CandidateSnapshotId::parse("a".repeat(21)).unwrap();
        let runtime = || {
            Arc::new(RuntimeError::CoreRejectedConfig {
                core_kind: None,
                message: "private diagnostic text".into(),
                candidate_snapshot_id: Some(id.clone()),
            })
        };
        let error = || {
            anyhow::Error::new(ConfigError::Commit {
                domain: ConfigDomain::Clash,
                source: CommitAborted::RuntimeRefused {
                    errors: vec![runtime()],
                    source: std::io::Error::other("private source").into(),
                },
            })
            .context("rejected")
        };
        let full =
            application_error_for_target(ResponseVisibility::Full, RpcTarget::Desktop, error());
        assert_eq!(
            full.domain_error.unwrap().0["source"]["errors"][0]["candidate_snapshot_id"],
            id.as_str()
        );
        let direct =
            application_error_for_target(ResponseVisibility::Full, RpcTarget::Desktop, runtime());
        assert_eq!(
            direct.domain_error.unwrap().0["candidate_snapshot_id"],
            id.as_str()
        );
        for target in [RpcTarget::Http, RpcTarget::Local] {
            for remote in [
                application_error_for_target(ResponseVisibility::Full, target, error()),
                application_error_for_target(ResponseVisibility::Full, target, runtime()),
            ] {
                let wire = serde_json::to_string(&remote).unwrap();
                assert!(!wire.contains("candidate_snapshot_id"));
                assert!(!wire.contains(id.as_str()));
                assert!(!wire.contains("private"));
            }
            let ordinary = application_error_for_target(
                ResponseVisibility::Full,
                target,
                anyhow::anyhow!("ordinary failure"),
            );
            assert_eq!(ordinary.message, "ordinary failure");
        }
        for public in [
            application_error_for(ResponseVisibility::Full, error()),
            application_error_for(ResponseVisibility::Public, error()),
            application_error_for(ResponseVisibility::Public, runtime()),
        ] {
            let wire = serde_json::to_string(&public).unwrap();
            assert!(!wire.contains("candidate_snapshot_id"));
            assert!(!wire.contains(id.as_str()));
            assert!(!wire.contains("private"));
        }
    }
}
