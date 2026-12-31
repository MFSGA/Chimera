//! Typed response privacy from the pinned ref. Project before serialization.
use crate::audit::{CompletionSummary, summarize_mutation, summarize_public_mutation};
use chimera_config::{
    clash::config::{
        TransparentProxyMode, TransparentProxyValidationError, clash_strategy::PickPortError,
    },
    runtime::executor::RuntimePipelineError,
};
use chimera_contracts::{
    core_install::InstallCoreBinaryError,
    ports::PortResolveError,
    profiles::command_failure::{CommitFailureReason, ProfileFailure},
    runtime::{Degradation, DegradationReason, MutationOutcome},
    runtime_error::{RuntimeCheckUnavailable, RuntimeError},
};
use chimera_profile_transform::RuntimeBuildError;
use chimera_rpc_protocol::{ResponseVisibility, RpcError, types::*};

pub trait RpcResponseProjection: Sized {
    /// Extract audit completion metadata from the original typed value before projection or encoding.
    fn summarize_completion(&self) -> CompletionSummary;

    /// Project (when `ResponseVisibility::Public`) and encode the reply to JSON.
    fn encode_for_visibility(
        self,
        visibility: ResponseVisibility,
    ) -> Result<serde_json::Value, RpcError>;
}

impl<T: serde::Serialize> RpcResponseProjection for RpcMutationOutcome<T> {
    fn summarize_completion(&self) -> CompletionSummary {
        match self {
            Self::Full(outcome) => summarize_mutation(outcome),
            Self::Public(outcome) => summarize_public_mutation(outcome),
        }
    }

    fn encode_for_visibility(
        self,
        visibility: ResponseVisibility,
    ) -> Result<serde_json::Value, RpcError> {
        let encoded = match (visibility, self) {
            (ResponseVisibility::Full, Self::Full(outcome)) => serde_json::to_value(outcome),
            (ResponseVisibility::Public, Self::Full(outcome)) => {
                serde_json::to_value(project_mutation_outcome(outcome))
            }
            (_, Self::Public(outcome)) => serde_json::to_value(outcome),
        };
        encoded.map_err(|error| crate::error::application_error_for(visibility, error))
    }
}

impl RpcResponseProjection for RpcUnitMutationOutcome {
    fn summarize_completion(&self) -> CompletionSummary {
        self.0.summarize_completion()
    }

    fn encode_for_visibility(
        self,
        visibility: ResponseVisibility,
    ) -> Result<serde_json::Value, RpcError> {
        self.0.encode_for_visibility(visibility)
    }
}

impl RpcResponseProjection for RpcProfileMutationOutcome {
    fn summarize_completion(&self) -> CompletionSummary {
        self.0.summarize_completion()
    }

    fn encode_for_visibility(
        self,
        visibility: ResponseVisibility,
    ) -> Result<serde_json::Value, RpcError> {
        self.0.encode_for_visibility(visibility)
    }
}

impl RpcResponseProjection for RpcFolderMutationOutcome {
    fn summarize_completion(&self) -> CompletionSummary {
        self.0.summarize_completion()
    }

    fn encode_for_visibility(
        self,
        visibility: ResponseVisibility,
    ) -> Result<serde_json::Value, RpcError> {
        self.0.encode_for_visibility(visibility)
    }
}

impl RpcResponseProjection for RpcAppUpdateOutcome {
    fn summarize_completion(&self) -> CompletionSummary {
        CompletionSummary::NotReported
    }

    fn encode_for_visibility(
        self,
        visibility: ResponseVisibility,
    ) -> Result<serde_json::Value, RpcError> {
        let encoded = match (visibility, self) {
            (ResponseVisibility::Full, Self::Full(snapshot)) => serde_json::to_value(snapshot),
            (ResponseVisibility::Public, Self::Full(snapshot)) => {
                serde_json::to_value(AppUpdateSummary::from(&snapshot))
            }
            (_, Self::Public(summary)) => serde_json::to_value(summary),
        };
        encoded.map_err(|error| crate::error::application_error_for(visibility, error))
    }
}

impl RpcResponseProjection for RpcNetworkAutomationStatus {
    fn summarize_completion(&self) -> CompletionSummary {
        CompletionSummary::NotReported
    }

    fn encode_for_visibility(
        self,
        visibility: ResponseVisibility,
    ) -> Result<serde_json::Value, RpcError> {
        let encoded = match (visibility, self) {
            (ResponseVisibility::Full, Self::Full(status)) => serde_json::to_value(status),
            (ResponseVisibility::Public, Self::Full(status)) => {
                serde_json::to_value(NetworkAutomationSummary::from(&status))
            }
            (_, Self::Public(summary)) => serde_json::to_value(summary),
        };
        encoded.map_err(|error| crate::error::application_error_for(visibility, error))
    }
}

/// Project a rich [`MutationOutcome<T>`] onto [`PublicMutationOutcome<T>`] without cloning `T`.
pub(crate) fn project_mutation_outcome<T>(outcome: MutationOutcome<T>) -> PublicMutationOutcome<T> {
    match outcome {
        MutationOutcome::Committed {
            value,
            commits,
            notifications_pending,
        } => PublicMutationOutcome::Committed {
            value,
            commits,
            notifications_pending,
        },
        MutationOutcome::CommittedDegraded {
            value,
            commits,
            notifications_pending,
            degradations,
        } => PublicMutationOutcome::CommittedDegraded {
            value,
            commits,
            notifications_pending,
            degradations: degradations.iter().map(project_degradation).collect(),
        },
    }
}

fn project_degradation(degradation: &Degradation) -> PublicDegradation {
    let Degradation {
        phase,
        reason,
        message: _,
        retryable,
    } = degradation;
    PublicDegradation {
        phase: *phase,
        reason: project_degradation_reason(reason),
        retryable: *retryable,
    }
}

fn project_degradation_reason(reason: &DegradationReason) -> PublicDegradationReason {
    match reason {
        DegradationReason::LegacyConfigurationFailure { .. } => {
            PublicDegradationReason::LegacyConfigurationFailure
        }
        DegradationReason::RuntimeDeferred { cause } => PublicDegradationReason::RuntimeDeferred {
            cause: project_runtime_error(cause),
        },
        DegradationReason::RuntimeProductPublicationPending { .. } => {
            PublicDegradationReason::RuntimeProductPublicationPending
        }
        DegradationReason::ModeInterruptionFailed { cause } => {
            PublicDegradationReason::ModeInterruptionFailed { cause: *cause }
        }
        DegradationReason::ProfileInterruptionFailed { cause } => {
            PublicDegradationReason::ProfileInterruptionFailed { cause: *cause }
        }
        DegradationReason::ProxyInterruptionFailed { cause } => {
            PublicDegradationReason::ProxyInterruptionFailed { cause: *cause }
        }
        DegradationReason::ProxyCacheRefreshFailed => {
            PublicDegradationReason::ProxyCacheRefreshFailed
        }
        DegradationReason::JournalInvalid => PublicDegradationReason::JournalInvalid,
        DegradationReason::JobsJournalUnavailable => {
            PublicDegradationReason::JobsJournalUnavailable
        }
        DegradationReason::MaterializationDeferred => {
            PublicDegradationReason::MaterializationDeferred
        }
        DegradationReason::CleanupDeferred => PublicDegradationReason::CleanupDeferred,
        DegradationReason::ProfileAutoActivationFailed { profile: _, cause } => {
            PublicDegradationReason::ProfileAutoActivationFailed {
                cause: project_profile_failure(cause),
            }
        }
        DegradationReason::HttpServerUnavailable => PublicDegradationReason::HttpServerUnavailable,
        DegradationReason::LocalSocketUnavailable => {
            PublicDegradationReason::LocalSocketUnavailable
        }
    }
}

pub(crate) fn project_profile_failure(error: &ProfileFailure) -> PublicProfilesError {
    use ProfileFailure as F;
    use PublicProfilesError as P;
    match error {
        F::ProfileNotFound { .. } => P::ProfileNotFound,
        F::ProfileInUse { referrers, .. } => P::ProfileInUse {
            referrer_count: referrers.len(),
        },
        F::ReorderListSizeMismatch { .. } => P::ReorderListSizeMismatch,
        F::ReorderListDuplicate { .. } => P::ReorderListDuplicate,
        F::ValidationFailed { .. } => P::ValidationFailed,
        F::VersionConflict { .. } => P::VersionConflict,
        F::RevisionOverflow => P::RevisionOverflow,
        F::Commit { reason } => P::Commit {
            source: PublicCommitAborted {
                kind: match reason {
                    CommitFailureReason::WriteConfig => PublicCommitAbortedKind::WriteConfig,
                    CommitFailureReason::RecoverAfterWriteFailure => {
                        PublicCommitAbortedKind::RecoverAfterWriteFailure
                    }
                    CommitFailureReason::LocalWrite => PublicCommitAbortedKind::LocalWrite,
                    CommitFailureReason::PrepareAck => PublicCommitAbortedKind::PrepareAck,
                    CommitFailureReason::StateValidation => {
                        PublicCommitAbortedKind::StateValidation
                    }
                    CommitFailureReason::StateRecovery => PublicCommitAbortedKind::StateRecovery,
                    CommitFailureReason::RuntimeRefused => PublicCommitAbortedKind::RuntimeRefused,
                    CommitFailureReason::RuntimeFailed => PublicCommitAbortedKind::RuntimeFailed,
                },
                runtime_causes: Vec::new(),
            },
        },
        F::ProfileHasNoFile => P::ProfileHasNoFile,
        F::NotARemoteProfile => P::NotARemoteProfile,
        F::ProfileFileNotWritable { .. } => P::ProfileFileNotWritable,
        F::ProfileIdCollision { .. } => P::ProfileIdCollision,
        F::RefreshInProgress { .. } => P::RefreshInProgress,
        F::ProfileDeletedDuringRefresh { .. } => P::ProfileDeletedDuringRefresh,
        F::ProfileChangedDuringRefresh { .. } => P::ProfileChangedDuringRefresh,
        F::FingerprintDefinition { .. } => P::FingerprintDefinition,
        F::ShuttingDown => P::ShuttingDown,
        F::RefreshFailed => P::RefreshFailed,
        F::ImportFailed => P::ImportFailed,
        F::Persist => P::Persist,
        F::RuntimeCheck => P::RuntimeCheck,
        F::SourceTransaction => P::SourceTransaction,
        F::MaterializationFailed => P::MaterializationFailed,
        F::FetchSubscriptionFailed => P::FetchSubscriptionFailed,
        F::ProfileContentRejected => P::ContentRejectedWithoutDetails,
        F::Rpc => P::Rpc,
        F::ProfileSyncJobs => P::ProfileSyncJobs,
    }
}

fn project_transparent_proxy_mode(mode: TransparentProxyMode) -> PublicTransparentProxyMode {
    match mode {
        TransparentProxyMode::Disabled => PublicTransparentProxyMode::Disabled,
        TransparentProxyMode::Redir => PublicTransparentProxyMode::Redir,
        TransparentProxyMode::Tproxy => PublicTransparentProxyMode::Tproxy,
    }
}

fn project_transparent_proxy_validation(
    error: &TransparentProxyValidationError,
) -> PublicTransparentProxyValidationKind {
    match error {
        TransparentProxyValidationError::UnsupportedTarget => {
            PublicTransparentProxyValidationKind::UnsupportedTarget
        }
        TransparentProxyValidationError::TunConflict => {
            PublicTransparentProxyValidationKind::TunConflict
        }
        TransparentProxyValidationError::MissingListener { mode } => {
            PublicTransparentProxyValidationKind::MissingListener {
                mode: project_transparent_proxy_mode(*mode),
            }
        }
        TransparentProxyValidationError::ZeroPort => PublicTransparentProxyValidationKind::ZeroPort,
        TransparentProxyValidationError::EmptyTarget => {
            PublicTransparentProxyValidationKind::EmptyTarget
        }
        TransparentProxyValidationError::InvalidInterface { .. } => {
            PublicTransparentProxyValidationKind::InvalidInterface
        }
        TransparentProxyValidationError::DuplicateInterface => {
            PublicTransparentProxyValidationKind::DuplicateInterface
        }
        TransparentProxyValidationError::TooManyInterfaces => {
            PublicTransparentProxyValidationKind::TooManyInterfaces
        }
    }
}

fn project_runtime_pipeline_error(error: &RuntimePipelineError) -> PublicRuntimePipelineKind {
    match error {
        RuntimePipelineError::ExecuteScript { .. } => PublicRuntimePipelineKind::ExecuteScript,
        RuntimePipelineError::SelectedProfileNotFound { .. } => {
            PublicRuntimePipelineKind::SelectedProfileNotFound
        }
        RuntimePipelineError::SelectedProfileNotConfig { .. } => {
            PublicRuntimePipelineKind::SelectedProfileNotConfig
        }
        RuntimePipelineError::CompositionMemberInvalid { .. } => {
            PublicRuntimePipelineKind::CompositionMemberInvalid
        }
        RuntimePipelineError::ContentSource { .. } => PublicRuntimePipelineKind::ContentSource,
        RuntimePipelineError::ParseProfile { .. } => PublicRuntimePipelineKind::ParseProfile,
        RuntimePipelineError::Snapshot { .. } => PublicRuntimePipelineKind::Snapshot,
        RuntimePipelineError::Internal { .. } => PublicRuntimePipelineKind::Internal,
    }
}

fn project_runtime_build_error(error: &RuntimeBuildError) -> PublicRuntimeBuildKind {
    match error {
        RuntimeBuildError::StartScriptRunner { .. } => PublicRuntimeBuildKind::StartScriptRunner,
        RuntimeBuildError::ValidateProfiles { .. } => PublicRuntimeBuildKind::ValidateProfiles,
        RuntimeBuildError::ValidateTransparentProxy { source } => {
            PublicRuntimeBuildKind::ValidateTransparentProxy {
                reason: project_transparent_proxy_validation(source),
            }
        }
        RuntimeBuildError::TransparentProxyRequiresServiceMode => {
            PublicRuntimeBuildKind::TransparentProxyRequiresServiceMode
        }
        RuntimeBuildError::RunPipeline { source } => PublicRuntimeBuildKind::RunPipeline {
            stage: project_runtime_pipeline_error(source),
        },
        RuntimeBuildError::TransformsFailed { .. } => PublicRuntimeBuildKind::TransformsFailed,
        RuntimeBuildError::SerializeFinalConfig { .. } => {
            PublicRuntimeBuildKind::SerializeFinalConfig
        }
        RuntimeBuildError::BuildWorker { .. } => PublicRuntimeBuildKind::BuildWorker,
        RuntimeBuildError::ProjectArtifact { .. } => PublicRuntimeBuildKind::ProjectArtifact,
        RuntimeBuildError::UnsupportedDnsCore { .. } => PublicRuntimeBuildKind::UnsupportedDnsCore,
        RuntimeBuildError::ConfigNotMapping => PublicRuntimeBuildKind::ConfigNotMapping,
        RuntimeBuildError::PolicyViolation { .. } => PublicRuntimeBuildKind::PolicyViolation,
        RuntimeBuildError::UnsupportedConfigValues { .. } => {
            PublicRuntimeBuildKind::UnsupportedConfigValues
        }
    }
}

fn project_port_resolve_error(error: &PortResolveError) -> PublicPortResolveKind {
    match error {
        PortResolveError::ResolvePort { field, source } => match source {
            PickPortError::PortNotAvailable { port } => PublicPortResolveKind::PortNotAvailable {
                field: *field,
                port: *port,
            },
            PickPortError::NoOpenPort => PublicPortResolveKind::NoOpenPort { field: *field },
        },
        PortResolveError::PortConflict {
            first,
            second,
            port,
        } => PublicPortResolveKind::PortConflict {
            first: *first,
            second: *second,
            port: *port,
        },
    }
}

fn project_install_core_binary_error(
    error: &InstallCoreBinaryError,
) -> PublicInstallCoreBinaryKind {
    match error {
        InstallCoreBinaryError::AuthorizeCoreCopy { core, .. } => {
            PublicInstallCoreBinaryKind::AuthorizeCoreCopy { core: *core }
        }
        InstallCoreBinaryError::StartElevatedCopy { core, .. } => {
            PublicInstallCoreBinaryKind::StartElevatedCopy { core: *core }
        }
        InstallCoreBinaryError::ElevatedCopyFailed {
            core, exit_code, ..
        } => PublicInstallCoreBinaryKind::ElevatedCopyFailed {
            core: *core,
            exit_code: *exit_code,
        },
        InstallCoreBinaryError::PathNotUtf8 { .. } => PublicInstallCoreBinaryKind::PathNotUtf8,
    }
}

fn project_check_unavailable(error: &RuntimeCheckUnavailable) -> PublicRuntimeCheckUnavailableKind {
    match error {
        RuntimeCheckUnavailable::Backend { kind, .. } => {
            PublicRuntimeCheckUnavailableKind::Backend { core_kind: *kind }
        }
        RuntimeCheckUnavailable::CandidateUnavailable { .. } => {
            PublicRuntimeCheckUnavailableKind::CandidateUnavailable
        }
        RuntimeCheckUnavailable::NoEndpoint { .. } => PublicRuntimeCheckUnavailableKind::NoEndpoint,
        RuntimeCheckUnavailable::HostUnsupported { .. } => {
            PublicRuntimeCheckUnavailableKind::HostUnsupported
        }
        RuntimeCheckUnavailable::NotChecked { .. } => PublicRuntimeCheckUnavailableKind::NotChecked,
        RuntimeCheckUnavailable::Other { .. } => PublicRuntimeCheckUnavailableKind::Other,
    }
}

pub(crate) fn project_runtime_error(error: &RuntimeError) -> PublicRuntimeError {
    match error {
        RuntimeError::ShuttingDown => PublicRuntimeError::ShuttingDown,
        RuntimeError::OwnerUnresponsive { .. } => PublicRuntimeError::OwnerUnresponsive,
        RuntimeError::ApplyRuntime { failure, .. } => PublicRuntimeError::ApplyRuntime {
            core_kind: failure.kind,
        },
        RuntimeError::StopCore { failure } => PublicRuntimeError::StopCore {
            core_kind: failure.kind,
        },
        RuntimeError::RecoverRuntime { failure } => PublicRuntimeError::RecoverRuntime {
            core_kind: failure.kind,
        },
        RuntimeError::RecoverServiceEndpoint { failure } => {
            PublicRuntimeError::RecoverServiceEndpoint {
                core_kind: failure.kind,
            }
        }
        RuntimeError::RefreshStatus { failure } => PublicRuntimeError::RefreshStatus {
            core_kind: failure.kind,
        },
        RuntimeError::InstallService { failure } => PublicRuntimeError::InstallService {
            core_kind: failure.kind,
        },
        RuntimeError::StartService { failure } => PublicRuntimeError::StartService {
            core_kind: failure.kind,
        },
        RuntimeError::StopService { failure } => PublicRuntimeError::StopService {
            core_kind: failure.kind,
        },
        RuntimeError::RestartService { failure } => PublicRuntimeError::RestartService {
            core_kind: failure.kind,
        },
        RuntimeError::UpdateService { failure } => PublicRuntimeError::UpdateService {
            core_kind: failure.kind,
        },
        RuntimeError::UninstallService { failure } => PublicRuntimeError::UninstallService {
            core_kind: failure.kind,
        },
        RuntimeError::MoveHost { host, failure } => PublicRuntimeError::MoveHost {
            host: *host,
            core_kind: failure.kind,
        },
        RuntimeError::ServiceHostsCore => PublicRuntimeError::ServiceHostsCore,
        RuntimeError::ConfigurationNotInEffect { .. } => {
            PublicRuntimeError::ConfigurationNotInEffect
        }
        RuntimeError::BuildRuntime { source, .. } => PublicRuntimeError::BuildRuntime {
            source: project_runtime_build_error(source),
        },
        RuntimeError::AllocateRuntimeRevision { .. } => PublicRuntimeError::AllocateRuntimeRevision,
        RuntimeError::PublishRuntime { .. } => PublicRuntimeError::PublishRuntime,
        RuntimeError::ResolvePort { source } => PublicRuntimeError::ResolvePort {
            source: project_port_resolve_error(source),
        },
        RuntimeError::ResolveCoreBinary { source, .. } => {
            let core = match source {
                chimera_contracts::core_spec::CoreSpecError::CoreBlock { core, .. }
                | chimera_contracts::core_spec::CoreSpecError::FindCoreBinary { core, .. } => *core,
                chimera_contracts::core_spec::CoreSpecError::InvalidPath { .. } => {
                    return PublicRuntimeError::InvalidCorePath;
                }
            };
            PublicRuntimeError::ResolveCoreBinary { core }
        }
        RuntimeError::InstallCoreBinary { source } => PublicRuntimeError::InstallCoreBinary {
            source: project_install_core_binary_error(source),
        },
        RuntimeError::PrepareServiceInstallPrompt { .. } => {
            PublicRuntimeError::PrepareServiceInstallPrompt
        }
        RuntimeError::ReadCoreVersion { source } => {
            let core = match source {
                chimera_contracts::core_version::CoreVersionError::RunCoreVersion {
                    core, ..
                }
                | chimera_contracts::core_version::CoreVersionError::CoreVersionExit {
                    core, ..
                }
                | chimera_contracts::core_version::CoreVersionError::CoreVersionNotReported {
                    core,
                } => *core,
            };
            PublicRuntimeError::ReadCoreVersion { core }
        }
        RuntimeError::CoreRejectedConfig { core_kind, .. } => {
            PublicRuntimeError::CoreRejectedConfig {
                core_kind: *core_kind,
            }
        }
        RuntimeError::CheckUnavailable { reason, .. } => PublicRuntimeError::CheckUnavailable {
            reason: project_check_unavailable(reason),
        },
        RuntimeError::CoreRolledBack { .. } => PublicRuntimeError::CoreRolledBack,
        RuntimeError::SubmissionUnobserved { failure, .. } => {
            PublicRuntimeError::SubmissionUnobserved {
                core_kind: failure.kind,
            }
        }
        RuntimeError::NoRuntimeConfig => PublicRuntimeError::NoRuntimeConfig,
        RuntimeError::RuntimeSnapshotChanged => PublicRuntimeError::RuntimeSnapshotChanged,
        RuntimeError::RuntimeNodeNotFound { .. } => PublicRuntimeError::RuntimeNodeNotFound,
    }
}

use crate::error::{IpcError, IpcErrorKind};
use chimera_config::application::RemoteAccessError;
use chimera_contracts::{system_dns::SystemDnsError, system_proxy::OsProxyError};
use chimera_core::{
    client::{
        ClashReadError, CoreLogReadError, ProfileSyncReadError,
        http_server::HttpServerControlError, local_socket::LocalSocketControlError,
    },
    logs::query::CoreLogError,
    state::config_error::ConfigError,
    storage::StorageOperationError,
};
use chimera_runtime_values::{
    app_update::AppUpdateSummary, effects::EffectsError, hotkey::HotkeyParseError,
    mutation::CommitAborted, network_automation::NetworkAutomationSummary,
};
const PUBLIC_INTERNAL_MESSAGE: &str = "internal error";
pub(crate) fn project_public_ipc_error(ipc: &IpcError) -> IpcError {
    match ipc.kind_ref() {
        IpcErrorKind::Unknown => IpcError::public_unknown(PUBLIC_INTERNAL_MESSAGE),
        IpcErrorKind::FirstRun(error) => {
            let projected = PublicFailure::FirstRun(**error);
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::Public(failure) => {
            let message = public_failure_message(failure).to_owned();
            IpcError::public((**failure).clone(), message)
        }
        IpcErrorKind::Profiles(error) => {
            let projected = PublicFailure::Profiles(project_profile_failure(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::Runtime(error) => {
            let projected = PublicFailure::Runtime(project_runtime_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::Config(error) => {
            let projected = PublicFailure::Config(project_config_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::Storage(error) => {
            let projected = PublicFailure::Storage(project_storage_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::SystemDns(error) => {
            let projected = PublicFailure::SystemDns(project_system_dns_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::SystemProxy(error) => {
            let projected = PublicFailure::SystemProxy(project_os_proxy_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::Effects(error) => {
            let projected = PublicFailure::Effects(project_effects_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::HttpServer(error) => {
            let projected = PublicFailure::HttpServer(project_http_server_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::LocalSocket(error) => {
            let projected = PublicFailure::LocalSocket(project_local_socket_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::ClashRead(error) => {
            let projected = PublicFailure::ClashRead(project_clash_read_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::CoreLogRead(error) => {
            let projected = PublicFailure::CoreLogRead(project_core_log_read_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
        IpcErrorKind::ProfileSyncRead(error) => {
            let projected = PublicFailure::ProfileSyncRead(project_profile_sync_read_error(error));
            let message = public_failure_message(&projected).to_owned();
            IpcError::public(projected, message)
        }
    }
}

fn public_failure_message(failure: &PublicFailure) -> &'static str {
    match failure {
        PublicFailure::Profiles(_) => "profile operation failed",
        PublicFailure::Runtime(_) => "runtime operation failed",
        PublicFailure::Config(_) => "configuration operation failed",
        PublicFailure::Storage(_) => "storage operation failed",
        PublicFailure::SystemDns(_) => "system DNS operation failed",
        PublicFailure::SystemProxy(_) => "system proxy operation failed",
        PublicFailure::Effects(_) => "effect application failed",
        PublicFailure::HttpServer(_) => "HTTP server operation failed",
        PublicFailure::LocalSocket(_) => "local socket operation failed",
        PublicFailure::ClashRead(_) => "Clash API read failed",
        PublicFailure::CoreLogRead(error) => public_core_log_message(*error),
        PublicFailure::ProfileSyncRead(_) => "profile sync read failed",
        PublicFailure::FirstRun(_) => "first-run operation failed",
        PublicFailure::Core { .. } => "core operation failed",
    }
}

fn public_core_log_message(error: PublicCoreLogReadError) -> &'static str {
    match error {
        PublicCoreLogReadError::InvalidRequest => "invalid core log request",
        PublicCoreLogReadError::CursorExpired => "core log cursor expired",
        PublicCoreLogReadError::RecordGone => "core log record unavailable",
        PublicCoreLogReadError::TooLarge => "core log record too large",
        PublicCoreLogReadError::Unavailable => "core log storage unavailable",
    }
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

fn project_hotkey_error(error: &HotkeyParseError) -> PublicHotkeyErrorKind {
    match error {
        HotkeyParseError::MalformedEntry { .. } => PublicHotkeyErrorKind::MalformedEntry,
        HotkeyParseError::UnknownFunction { .. } => PublicHotkeyErrorKind::UnknownFunction,
        HotkeyParseError::EmptyKeySegment { .. } => PublicHotkeyErrorKind::EmptyKeySegment,
        HotkeyParseError::UnsupportedAccelerator { .. } => {
            PublicHotkeyErrorKind::UnsupportedAccelerator
        }
        HotkeyParseError::MissingSuperKey { .. } => PublicHotkeyErrorKind::MissingSuperKey,
        HotkeyParseError::DuplicateAccelerator { .. } => {
            PublicHotkeyErrorKind::DuplicateAccelerator
        }
    }
}

pub(crate) fn project_config_error(error: &ConfigError) -> PublicConfigError {
    match error {
        ConfigError::LeaveNightlyChannel { .. } => PublicConfigError::LeaveNightlyChannel,
        ConfigError::InvalidUpdateSources { .. } => PublicConfigError::InvalidUpdateSources,
        ConfigError::InvalidCoreLogs { .. } => PublicConfigError::InvalidCoreLogs,
        ConfigError::InvalidPublicIpProbeSources { .. } => {
            PublicConfigError::InvalidPublicIpProbeSources
        }
        ConfigError::InvalidLatencyTimeout { .. } => PublicConfigError::InvalidLatencyTimeout,
        ConfigError::InvalidThemeContrastLevel { .. } => {
            PublicConfigError::InvalidThemeContrastLevel
        }
        ConfigError::InvalidRemoteAccess { reason } => PublicConfigError::InvalidRemoteAccess {
            reason: match reason {
                RemoteAccessError::PortZero => PublicRemoteAccessErrorKind::PortZero,
                RemoteAccessError::AnonymousBeyondOperator { .. } => {
                    PublicRemoteAccessErrorKind::AnonymousBeyondOperator
                }
                RemoteAccessError::UseDedicatedCommand => {
                    PublicRemoteAccessErrorKind::UseDedicatedCommand
                }
                RemoteAccessError::OptionalAuthenticationBeyondLocal => {
                    PublicRemoteAccessErrorKind::OptionalAuthenticationBeyondLocal
                }
                RemoteAccessError::NetworkRequiresTls => {
                    PublicRemoteAccessErrorKind::NetworkRequiresTls
                }
                RemoteAccessError::LanAllowEmpty => PublicRemoteAccessErrorKind::LanAllowEmpty,
            },
        },
        ConfigError::InvalidNetworkAutomation { .. } => PublicConfigError::InvalidNetworkAutomation,
        ConfigError::ValidateHotkeyCapability => PublicConfigError::ValidateHotkeyCapability,
        ConfigError::ValidateHotkeys { source } => PublicConfigError::ValidateHotkeys {
            reason: project_hotkey_error(source),
        },
        ConfigError::WorkflowNotReady { .. } => PublicConfigError::WorkflowNotReady,
        ConfigError::ShuttingDown { .. } => PublicConfigError::ShuttingDown,
        ConfigError::OwnerStopped { .. } => PublicConfigError::OwnerStopped,
        ConfigError::SessionStateStopped => PublicConfigError::SessionStateStopped,
        ConfigError::InvalidTransparentProxy { source } => {
            PublicConfigError::InvalidTransparentProxy {
                reason: project_transparent_proxy_validation(source),
            }
        }
        ConfigError::TransparentProxyRequiresServiceMode => {
            PublicConfigError::TransparentProxyRequiresServiceMode
        }
        ConfigError::VersionConflict { .. } => PublicConfigError::VersionConflict,
        ConfigError::Commit { source, .. } => PublicConfigError::Commit {
            source: project_commit_aborted(source),
        },
        ConfigError::PersistSessionState { .. } => PublicConfigError::PersistSessionState,
    }
}

fn project_storage_error(error: &StorageOperationError) -> PublicStorageError {
    match error {
        StorageOperationError::RevisionConflict { .. } => PublicStorageError::RevisionConflict,
        StorageOperationError::SnapshotDestinationExists { .. } => {
            PublicStorageError::SnapshotDestinationExists
        }
        StorageOperationError::OpenDatabase { .. } => PublicStorageError::OpenDatabase,
        StorageOperationError::InspectDatabase { .. } => PublicStorageError::InspectDatabase,
        StorageOperationError::PreserveDatabase { .. } => PublicStorageError::PreserveDatabase,
        StorageOperationError::BeginTransaction { .. } => PublicStorageError::BeginTransaction,
        StorageOperationError::OpenTable { .. } => PublicStorageError::OpenTable,
        StorageOperationError::ReadItem { .. } => PublicStorageError::ReadItem,
        StorageOperationError::WriteItem { .. } => PublicStorageError::WriteItem,
        StorageOperationError::RemoveItem { .. } => PublicStorageError::RemoveItem,
        StorageOperationError::ListItems { .. } => PublicStorageError::ListItems,
        StorageOperationError::CommitTransaction { .. } => PublicStorageError::CommitTransaction,
        StorageOperationError::DecodeValue { .. } => PublicStorageError::DecodeValue,
        StorageOperationError::EncodeValue { .. } => PublicStorageError::EncodeValue,
    }
}

pub(crate) fn project_system_dns_error(error: &SystemDnsError) -> PublicSystemDnsError {
    match error {
        SystemDnsError::AuthorizeDnsFlush { .. } => PublicSystemDnsError::AuthorizeDnsFlush,
        SystemDnsError::RunFlushCommand { .. } => PublicSystemDnsError::RunFlushCommand,
        SystemDnsError::FlushRejected { code, .. } => {
            PublicSystemDnsError::FlushRejected { exit_code: *code }
        }
        SystemDnsError::Unsupported => PublicSystemDnsError::Unsupported,
    }
}

fn project_os_proxy_error(error: &OsProxyError) -> PublicOsProxyError {
    match error {
        OsProxyError::ReadOsProxy { .. } => PublicOsProxyError::ReadOsProxy,
        OsProxyError::WriteOsProxy { enable, port, .. } => PublicOsProxyError::WriteOsProxy {
            enable: *enable,
            port: *port,
        },
    }
}

pub(crate) fn project_effects_error(error: &EffectsError) -> PublicEffectsError {
    match error {
        EffectsError::EffectsStopped => PublicEffectsError::EffectsStopped,
    }
}

fn project_http_server_error(error: &HttpServerControlError) -> PublicHttpServerError {
    match error {
        HttpServerControlError::ReadStatusUnsupported => {
            PublicHttpServerError::ReadStatusUnsupported
        }
        HttpServerControlError::ChangeUnsupported => PublicHttpServerError::ChangeUnsupported,
        HttpServerControlError::ReadStatus { .. } => PublicHttpServerError::ReadStatus,
    }
}

fn project_local_socket_error(error: &LocalSocketControlError) -> PublicLocalSocketError {
    match error {
        LocalSocketControlError::ReadStatusUnsupported => {
            PublicLocalSocketError::ReadStatusUnsupported
        }
        LocalSocketControlError::ChangeUnsupported => PublicLocalSocketError::ChangeUnsupported,
        LocalSocketControlError::ReadStatus { .. } => PublicLocalSocketError::ReadStatus,
    }
}

pub(crate) fn project_clash_read_error(error: &ClashReadError) -> PublicClashReadError {
    match error {
        ClashReadError::SettingsUnavailable => PublicClashReadError::SettingsUnavailable,
        ClashReadError::ProxiesUnavailable => PublicClashReadError::ProxiesUnavailable,
        ClashReadError::UnknownGroup => PublicClashReadError::UnknownGroup,
        ClashReadError::UnknownProxy => PublicClashReadError::UnknownProxy,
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

fn project_core_log_read_error(error: &CoreLogReadError) -> PublicCoreLogReadError {
    match error {
        CoreLogReadError::InvalidRequest => PublicCoreLogReadError::InvalidRequest,
        CoreLogReadError::CursorExpired => PublicCoreLogReadError::CursorExpired,
        CoreLogReadError::RecordGone => PublicCoreLogReadError::RecordGone,
        CoreLogReadError::TooLarge => PublicCoreLogReadError::TooLarge,
        CoreLogReadError::Unavailable => PublicCoreLogReadError::Unavailable,
    }
}

pub(crate) fn project_core_log_error(error: &CoreLogError) -> PublicCoreLogReadError {
    match error {
        CoreLogError::InvalidRequest => PublicCoreLogReadError::InvalidRequest,
        CoreLogError::CursorExpired => PublicCoreLogReadError::CursorExpired,
        CoreLogError::RecordGone => PublicCoreLogReadError::RecordGone,
        CoreLogError::TooLarge => PublicCoreLogReadError::TooLarge,
        CoreLogError::Unavailable(_) => PublicCoreLogReadError::Unavailable,
    }
}

fn project_profile_sync_read_error(error: &ProfileSyncReadError) -> PublicProfileSyncReadError {
    match error {
        ProfileSyncReadError::UnknownProfile => PublicProfileSyncReadError::UnknownProfile,
        ProfileSyncReadError::NotRemote => PublicProfileSyncReadError::NotRemote,
        ProfileSyncReadError::InvalidCursor => PublicProfileSyncReadError::InvalidCursor,
        ProfileSyncReadError::Unavailable => PublicProfileSyncReadError::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_contracts::runtime::{CommitReceipt, DegradationPhase, RuntimeCommitStatus};
    use chimera_contracts::runtime_error::CoreFailure;
    use std::sync::Arc;

    #[test]
    fn public_mutation_preserves_receipts_and_projects_actual_degradations() {
        let outcome = MutationOutcome::from_parts(
            (),
            vec![
                Degradation {
                    phase: DegradationPhase::RuntimeApply,
                    reason: DegradationReason::RuntimeDeferred {
                        cause: Arc::new(RuntimeError::ApplyRuntime {
                            candidate_snapshot_id: None,
                            failure: CoreFailure {
                                kind: None,
                                message: "private-token".into(),
                                retryable: true,
                                operation_id: Some("op-1".into()),
                            },
                        }),
                    },
                    message: "private-path".into(),
                    retryable: true,
                },
                Degradation {
                    phase: DegradationPhase::RuntimePublish,
                    reason: DegradationReason::RuntimeProductPublicationPending {
                        target: "private-target".into(),
                    },
                    message: "private-target".into(),
                    retryable: true,
                },
                Degradation {
                    phase: DegradationPhase::RuntimeApply,
                    reason: DegradationReason::ProfileAutoActivationFailed {
                        profile: chimera_config::profile::ProfileId("private-profile".into()),
                        cause: Box::new(ProfileFailure::VersionConflict {
                            expected: 1,
                            actual: 2,
                            cleanup: Some("private-cleanup".into()),
                        }),
                    },
                    message: "private-diagnostic".into(),
                    retryable: false,
                },
            ],
        )
        .with_commit(CommitReceipt {
            operation_id: Some("op-1".into()),
            domain: "profiles".into(),
            source_version: 7,
            runtime: RuntimeCommitStatus::Deferred,
        });
        let rpc = RpcUnitMutationOutcome::from(outcome);
        let summary = rpc.summarize_completion();
        let full = rpc
            .clone()
            .encode_for_visibility(ResponseVisibility::Full)
            .unwrap();
        let public = rpc
            .encode_for_visibility(ResponseVisibility::Public)
            .unwrap();
        assert_eq!(public["status"], "committed_degraded");
        assert_eq!(public["commits"], full["commits"]);
        assert_eq!(
            public["notifications_pending"],
            full["notifications_pending"]
        );
        assert_eq!(
            public["degradations"][0]["reason"]["cause"]["kind"],
            "apply_runtime"
        );
        assert_eq!(
            public["degradations"][1]["reason"]["code"],
            "runtime_product_publication_pending"
        );
        assert_eq!(
            public["degradations"][2]["reason"]["cause"]["kind"],
            "version_conflict"
        );
        assert!(!public.to_string().contains("private-"));
        assert!(full.to_string().contains("private-token"));
        assert!(matches!(
            summary,
            CompletionSummary::Mutation {
                degradation_count: 3,
                ..
            }
        ));
    }

    #[test]
    fn legacy_configuration_failure_keeps_receipt_without_public_diagnostics() {
        use chimera_contracts::runtime::{CommitReceipt, DegradationPhase, RuntimeCommitStatus};
        let outcome = MutationOutcome::from_parts(
            (),
            vec![Degradation {
                phase: DegradationPhase::LegacyMirror,
                reason: DegradationReason::LegacyConfigurationFailure {
                    legacy_code: "private-code".into(),
                },
                message: "private-diagnostic".into(),
                retryable: true,
            }],
        )
        .with_commit(CommitReceipt {
            operation_id: None,
            domain: "application".into(),
            source_version: 2,
            runtime: RuntimeCommitStatus::Unchanged,
        });
        let result = RpcUnitMutationOutcome::from(outcome);
        let full = result
            .clone()
            .encode_for_visibility(ResponseVisibility::Full)
            .unwrap();
        let public = result
            .encode_for_visibility(ResponseVisibility::Public)
            .unwrap();
        assert_eq!(public["commits"], full["commits"]);
        assert_eq!(
            public["degradations"][0]["reason"]["code"],
            "legacy_configuration_failure"
        );
        assert!(!public.to_string().contains("private-"));
        assert!(full.to_string().contains("private-code"));
        assert!(full.to_string().contains("private-diagnostic"));
    }

    #[test]
    fn public_error_uses_typed_cause_through_context_without_leaking_text() {
        let error = anyhow::Error::new(RuntimeError::CheckUnavailable {
            candidate_snapshot_id: None,
            reason: RuntimeCheckUnavailable::NoEndpoint {
                reason: "private-endpoint".into(),
            },
        })
        .context("private-context");
        let envelope = crate::error::application_error_for(ResponseVisibility::Public, error);
        let wire = serde_json::to_value(envelope).unwrap();
        assert_eq!(wire["domain_error"]["domain"], "runtime");
        assert_eq!(wire["domain_error"]["error"]["kind"], "check_unavailable");
        assert_eq!(
            wire["domain_error"]["error"]["reason"]["kind"],
            "no_endpoint"
        );
        assert!(!wire.to_string().contains("private-"));
    }
}
