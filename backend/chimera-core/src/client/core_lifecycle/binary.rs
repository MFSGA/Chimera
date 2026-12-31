//! Core binary replacement, retaining the ref stop/recover/install/restart order.
use super::{
    ports::PreparedCoreBinary,
    workflow::{RestartIntent, binary_replacement},
};
use crate::client::core_spec::core_kind;
use chimera_core_manager::{CoreError, CoreErrorKind};
use chimera_ipc::api::status::CoreState;

impl super::CoreLifecycleWorkflow {
    async fn direct_binary_status(
        &self,
    ) -> anyhow::Result<(bool, Option<chimera_core_manager::CoreKind>)> {
        // The direct endpoint cannot provide a router snapshot.
        // The selected core is desired state, not proof of what is currently
        // running. A confirmed live receipt identifies the active executable
        // even when an older host omits its applied-kind field. If the host is
        // running but cannot provide that proof, stop conservatively before
        // replacing a binary that may be in use.
        let active_receipt = match self.active_runtime_receipt().await {
            Ok(receipt) => receipt,
            Err(error) => {
                tracing::warn!(
                    %error,
                    "could not verify the active core before binary replacement; treating its identity as unknown"
                );
                None
            }
        };
        let status = self.core.status().await?;
        // Service status failures are projected to Stopped with timestamp 0;
        // that compatibility value is unknown, not proof that the process exited.
        let not_proven_stopped = active_receipt.is_some()
            || status.state_changed_at == 0
            || !matches!(status.state, CoreState::Stopped(_));
        Ok((
            not_proven_stopped,
            active_receipt.map(|receipt| receipt.core_spec.kind),
        ))
    }

    pub async fn replace_binary(
        &self,
        artifact: &PreparedCoreBinary,
    ) -> anyhow::Result<RestartIntent> {
        let (not_proven_stopped, active_kind) = if let Some(status) = self.refresh_status().await? {
            let observed = crate::client::runtime_recovery::ObservedRuntime::from_status(&status);
            let applied_kind = observed.confirmed_applied_kind(|| match &self.runtime_host {
                Some(host) => host.last_confirmed_runtime_receipt(),
                #[cfg(any(test, feature = "test-support"))]
                None => self.core.last_confirmed_runtime_receipt(),
                #[cfg(not(any(test, feature = "test-support")))]
                None => None,
            });
            let not_proven_stopped = !matches!(
                observed.state,
                Some(chimera_ipc::api::status::CoreStateDetail::Stopped { .. })
            );
            (not_proven_stopped, applied_kind)
        } else {
            self.direct_binary_status().await?
        };
        let target_kind = core_kind(artifact.target);
        let (needs_stop, restart) =
            binary_replacement(not_proven_stopped, active_kind, target_kind);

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
            let endpoint = self
                .core
                .install_endpoint(self.application.snapshot().state.enable_service_mode)
                .await?;
            let intent = self.replacement_intent(candidate.target).await?;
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
                self.commit_binary(needs_stop).await?;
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
            self.commit_binary(needs_stop).await?;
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
            self.installer.install(&request).await.map_err(|source| {
                std::sync::Arc::new(
                    chimera_contracts::runtime_error::RuntimeError::InstallCoreBinary { source },
                )
            })?;
        }
        Ok(restart)
    }

    async fn commit_binary(&self, needs_stop: bool) -> anyhow::Result<()> {
        if needs_stop {
            match self.core.stop().await {
                Ok(()) => {}
                Err(error)
                    if !self.core.outcome_uncertain()
                        && error
                            .downcast_ref::<CoreError>()
                            .is_some_and(|error| error.kind == Some(CoreErrorKind::NotStarted)) => {
                }
                Err(error) => return Err(error),
            }
        }
        // Ref: even a confirmed Stopped result does not prove quarantined
        // epochs are gone. Recover the selected endpoint before touching the
        // binary. A lost terminal must not authorize the install.
        self.core.recover_before_binary_install().await?;
        anyhow::ensure!(
            !self.core.outcome_uncertain(),
            "Core quarantine recovery is uncertain; refusing binary replacement"
        );

        Ok(())
    }
}
