//! Core binary replacement, retaining the ref stop/recover/install/restart order.
use super::{
    executor::LifecycleHost,
    ports::PreparedCoreBinary,
    workflow::{RestartIntent, binary_replacement},
};
use crate::client::{core_spec::core_kind, reconciler::plan::Trigger};
use chimera_core_manager::{CoreError, CoreErrorKind};
use chimera_ipc::api::status::CoreState;

pub async fn replace_binary(
    host: &(impl LifecycleHost + ?Sized),
    operation_id: chimera_core_manager::OperationId,
    artifact: PreparedCoreBinary,
) -> anyhow::Result<()> {
    let desired_core = host.application_config().core;

    let receipt = host.core().last_confirmed_runtime_receipt();
    let (not_proven_stopped, active_kind) = if let Some(status) =
        host.core().refresh_status().await.map_err(|error| {
            std::sync::Arc::new(
                chimera_contracts::runtime_error::RuntimeError::RefreshStatus {
                    failure: crate::client::runtime_error::core_failure(error),
                },
            )
        })? {
        let observed = crate::client::runtime_recovery::ObservedRuntime::from_status(&status);
        let applied_kind = observed.applied_kind.or_else(|| {
            receipt.as_deref().and_then(|receipt| {
                crate::client::runtime_recovery::confirmed_apply_kind(receipt, &observed)
            })
        });
        let not_proven_stopped = !matches!(
            observed.state,
            Some(chimera_ipc::api::status::CoreStateDetail::Stopped { .. })
        );
        (not_proven_stopped, applied_kind)
    } else {
        // The direct endpoint cannot provide a router snapshot.
        // The selected core is desired state, not proof of what is currently
        // running. A confirmed live receipt identifies the active executable
        // even when an older host omits its applied-kind field. If the host is
        // running but cannot provide that proof, stop conservatively before
        // replacing a binary that may be in use.
        let active_receipt = match host.core().active_runtime_receipt().await {
            Ok(receipt) => receipt,
            Err(error) => {
                tracing::warn!(
                    %error,
                    "could not verify the active core before binary replacement; treating its identity as unknown"
                );
                None
            }
        };
        let status = host.core().status().await?;
        // Service status failures are projected to Stopped with timestamp 0;
        // that compatibility value is unknown, not proof that the process exited.
        let not_proven_stopped = active_receipt.is_some()
            || status.state_changed_at == 0
            || !matches!(status.state, CoreState::Stopped(_));
        (
            not_proven_stopped,
            active_receipt.map(|receipt| receipt.core_spec.kind),
        )
    };
    let target_kind = core_kind(artifact.target);
    let (needs_stop, restart) = binary_replacement(not_proven_stopped, active_kind, target_kind);

    if let Some(managed) = &artifact.managed {
        let super::ports::ManagedInstall {
            candidate,
            installer,
            versions,
            ..
        } = managed.as_ref();
        use crate::actor_v2::endpoint::{CheckSubmission, CheckSupport, ExecutionHost};
        use chimera_contracts::core_compat::BlockReason;
        use chimera_contracts::core_install::managed::{
            CoreBinaryCompanionPaths, CoreBinaryInstallRequest, InstallCoreBinaryError,
        };
        anyhow::ensure!(
            candidate.target == artifact.target && candidate.target.has_compatibility_policy(),
            "unexpected managed slot"
        );
        let request = CoreBinaryInstallRequest {
            target: candidate.target,
            source: candidate.source.clone(),
            record: candidate.record.clone(),
            staging: candidate.staging.clone(),
            companion: candidate
                .companion
                .as_ref()
                .map(|files| CoreBinaryCompanionPaths {
                    staged: files.staged(),
                    staging: files.staging.clone(),
                }),
        };
        installer.check_space(&request).await?;
        let core_spec = crate::actor_v2::local_host::admitted_spec(
            candidate.target,
            candidate.source.clone(),
            &candidate.record.identity,
        )?;
        let endpoint = host
            .core()
            .install_endpoint(host.application_config().enable_service_mode)
            .await?;
        let intent = host.replacement_intent(candidate.target).await?;
        let config_bytes = intent.config_text.as_bytes().to_vec();
        let digest = intent.digest.clone();
        let ticket = if endpoint.host() == ExecutionHost::Service {
            endpoint.stage_core(candidate).await?
        } else {
            None
        };
        let checked = endpoint
            .check_config(CheckSubmission {
                core_spec,
                core_type: (&candidate.target).into(),
                config_bytes,
                digest,
                bundle: None,
                transaction: ticket.as_ref().map(|ticket| ticket.transaction),
            })
            .await;
        let installed: anyhow::Result<()> = async {
            let current = versions.resolve(candidate.target).await;
            match checked {
                CheckSupport::Ran(Ok(())) => {}
                CheckSupport::Ran(Err(error))
                    if endpoint.host() == ExecutionHost::Local
                        && error.kind == Some(CoreErrorKind::ConfigCheckFailed)
                        && matches!(
                            current,
                            Err(BlockReason::Missing | BlockReason::InvalidRecord)
                        ) => {}
                CheckSupport::Ran(Err(error)) => return Err(error.into()),
                CheckSupport::Unsupported { reason } => anyhow::bail!(reason),
            }
            if !candidate.target.is_alpha()
                && let Ok(installed) = current
                && !installed
                    .identity
                    .allows_replacement(candidate.target, candidate.record.identity.version())
            {
                anyhow::bail!("installed core changed during download; refusing downgrade");
            }
            commit_binary(host, needs_stop).await?;
            installer.install(&request).await?;
            Ok(())
        }
        .await;
        if let Some(mut ticket) = ticket {
            ticket.commit = installed.is_ok();
            if let Err(error) = endpoint.finish_core(&ticket).await {
                if ticket.commit {
                    return Err(InstallCoreBinaryError::Service {
                        core: candidate.target,
                        committed: true,
                        source: anyhow::anyhow!(error.to_string()),
                    }
                    .into());
                }
                tracing::warn!(%error,"failed to discard staged service core");
            }
        }
        installed?;
    } else {
        commit_binary(host, needs_stop).await?;
        let request = chimera_contracts::core_install::CoreBinaryInstallRequest {
            target: artifact.target,
            source: artifact.source.clone(),
            destination: artifact.destination.clone(),
            staging: artifact.staging.clone(),
            // Chimera's currently distributed core archives contain no companion
            // directory. Keep the upstream optional contract without inventing
            // Meow-specific or unsupported release contents.
            companion: None,
        };
        host.installer().install(&request).await.map_err(|source| {
            std::sync::Arc::new(
                chimera_contracts::runtime_error::RuntimeError::InstallCoreBinary { source },
            )
        })?;
    }
    if restart == RestartIntent::Owed {
        host.progress().lock().binary_restart = true;
        artifact.progress.restarting();
    } else if desired_core != artifact.target
        || host.progress().lock().run != Some(crate::client::reconciler::plan::RunIntent::Running)
    {
        return Ok(());
    }
    // A previously missing selected executable can now satisfy a pending start.
    host.reconcile_with_trigger(operation_id, Trigger::BinaryReplaced { restart: true })
        .await?;
    Ok(())
}

async fn commit_binary(
    host: &(impl LifecycleHost + ?Sized),
    needs_stop: bool,
) -> anyhow::Result<()> {
    if needs_stop {
        match host.core().stop().await {
            Ok(()) => {}
            Err(error)
                if !host.core().outcome_uncertain()
                    && error
                        .downcast_ref::<CoreError>()
                        .is_some_and(|error| error.kind == Some(CoreErrorKind::NotStarted)) => {}
            Err(error) => return Err(error),
        }
    }
    // Ref: even a confirmed Stopped result does not prove quarantined
    // epochs are gone. Recover the selected endpoint before touching the
    // binary. A lost terminal must not authorize the install.
    host.core().recover_before_binary_install().await?;
    anyhow::ensure!(
        !host.core().outcome_uncertain(),
        "Core quarantine recovery is uncertain; refusing binary replacement"
    );

    Ok(())
}
