//! Profile mutation facade. The actor remains the sole commit owner.
use super::ChimeraClient;
use super::reconciler::ports::RuntimeBuildPort;
use crate::{
    client::event_sink::StateChanged,
    state::profiles::{CommitReport, ProfilesError, ReorderOp},
};
use anyhow::anyhow;
use chimera_config::profile::{
    FolderId, NewProfileRequest, ProfileDefinition, ProfileId, ProfileLayout, ProfileMetadata,
    ProfileMetadataPatch, ProfileSource, RemoteProfileOptions, RemoteProfileOptionsPatch,
    TransformKind,
};
use chimera_contracts::runtime::{
    Degradation, DegradationPhase, DegradationReason, MutationOutcome,
};
use std::sync::Arc;
use struct_patch::Patch as _;

impl ChimeraClient {
    fn refresh_profiles(&self) {
        self.inner.proxies.invalidate();
        self.inner
            .ui_sink
            .state_changed(StateChanged::Profiles { files: Vec::new() });
    }

    async fn collect_post_commit_degradations(&self, report: &CommitReport) -> Vec<Degradation> {
        let mut degradations: Vec<Degradation> = report
            .degradations
            .iter()
            .map(|degradation| {
                tracing::warn!(
                    phase = ?degradation.phase,
                    code = ?degradation.code,
                    retryable = degradation.code.retryable(),
                    message = %degradation.message,
                    "profile commit completed with a degraded side effect",
                );
                crate::client::reconciler::profiles::map_profile_degradation(degradation)
            })
            .collect();
        degradations.extend(report.runtime_degradations.clone());
        degradations
    }

    async fn after_commit(&self, report: &CommitReport) -> MutationOutcome<()> {
        MutationOutcome::from_parts((), self.collect_post_commit_degradations(report).await)
            .with_commit(report.receipt.clone())
    }

    /// A failed second commit cannot erase the successfully created profile ID.
    async fn try_auto_activate_if_none(
        &self,
        profiles: &crate::client::profiles::ProfilesClient,
        uid: ProfileId,
    ) -> MutationOutcome<()> {
        match profiles.set_current_if_none(uid.clone()).await {
            Ok(None) => MutationOutcome::from_parts((), Vec::new()),
            Ok(Some(report)) => {
                self.refresh_profiles();
                self.after_commit(&report).await
            }
            Err(error) => MutationOutcome::from_parts(
                (),
                vec![auto_activation_failure_degradation(uid, &error)],
            ),
        }
    }

    pub async fn add_profile(
        &self,
        request: NewProfileRequest,
        initial_file: Option<String>,
    ) -> anyhow::Result<MutationOutcome<ProfileId>> {
        if matches!(
            request.definition.source(),
            Some(ProfileSource::Remote { .. })
        ) {
            return Err(anyhow!(
                "remote profiles must be created via import_profile"
            ));
        }
        let report = self.profiles_client()?.add(request, initial_file).await?;
        let created = report
            .created
            .clone()
            .ok_or_else(|| anyhow!("profile add committed without a created uid"))?;
        self.refresh_profiles();
        Ok(MutationOutcome::from_parts(
            created,
            self.collect_post_commit_degradations(&report).await,
        )
        .with_commit(report.receipt.clone()))
    }

    pub async fn probe_profile_url(
        &self,
        url: url::Url,
        options: Option<RemoteProfileOptionsPatch>,
    ) -> anyhow::Result<crate::profile_import::ProfileUrlProbe> {
        let mut option = RemoteProfileOptions::default();
        if let Some(patch) = options {
            option.apply(patch);
        }
        Ok(self.profiles_client()?.probe(url, option).await?)
    }

    pub async fn delete_profile(&self, uid: ProfileId) -> anyhow::Result<MutationOutcome<()>> {
        let report = self.profiles_client()?.delete(uid).await?;
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn reorder_profile(
        &self,
        active: ProfileId,
        over: ProfileId,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = self
            .profiles_client()?
            .reorder(ReorderOp::Move { active, over })
            .await?;
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn reorder_profiles_by_list(
        &self,
        list: Vec<ProfileId>,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = self
            .profiles_client()?
            .reorder(ReorderOp::ByList(list))
            .await?;
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn set_profile_layout(
        &self,
        layout: ProfileLayout,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = self.profiles_client()?.set_layout(layout).await?;
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn create_profile_folder(
        &self,
        name: String,
        members: Vec<ProfileId>,
    ) -> anyhow::Result<MutationOutcome<FolderId>> {
        let (report, folder) = self.profiles_client()?.create_folder(name, members).await?;
        self.refresh_profiles();
        Ok(MutationOutcome::from_parts(
            folder,
            self.collect_post_commit_degradations(&report).await,
        )
        .with_commit(report.receipt.clone()))
    }

    pub async fn set_proxy_group_layout(
        &self,
        profile: ProfileId,
        layout: chimera_config::profile::ProxyGroupLayout,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = self
            .profiles_client()?
            .set_proxy_group_layout(profile, layout)
            .await?;
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn create_proxy_group_folder(
        &self,
        profile: ProfileId,
        name: String,
        members: Vec<String>,
    ) -> anyhow::Result<MutationOutcome<FolderId>> {
        let (report, folder) = self
            .profiles_client()?
            .create_proxy_group_folder(profile, name, members)
            .await?;
        self.refresh_profiles();
        Ok(MutationOutcome::from_parts(
            folder,
            self.collect_post_commit_degradations(&report).await,
        )
        .with_commit(report.receipt.clone()))
    }

    pub async fn refresh_profile(
        &self,
        uid: ProfileId,
        patch: Option<RemoteProfileOptionsPatch>,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = self.profiles_client()?.refresh(uid, patch).await?;
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn patch_profile_metadata(
        &self,
        uid: ProfileId,
        patch: ProfileMetadataPatch,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = self.profiles_client()?.patch_metadata(uid, patch).await?;
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn patch_remote_profile_options(
        &self,
        uid: ProfileId,
        patch: RemoteProfileOptionsPatch,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = self
            .profiles_client()?
            .patch_remote_options(uid, patch)
            .await?;
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn replace_profile_definition(
        &self,
        uid: ProfileId,
        definition: ProfileDefinition,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = match self
            .profiles_client()?
            .replace_definition(uid, definition)
            .await
        {
            Ok(report) => report,
            Err(error) => {
                self.inner
                    .ui_sink
                    .state_changed(StateChanged::RuntimeTransformDiagnostics);
                return Err(error.into());
            }
        };
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn activate_profile(
        &self,
        uid: Option<ProfileId>,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = self.profiles_client()?.set_current(uid).await?;
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn set_global_transforms(
        &self,
        ids: Vec<ProfileId>,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = match self.profiles_client()?.set_global_transforms(ids).await {
            Ok(report) => report,
            Err(error) => {
                self.inner
                    .ui_sink
                    .state_changed(StateChanged::RuntimeTransformDiagnostics);
                return Err(error.into());
            }
        };
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn set_profile_valid_fields(
        &self,
        fields: Vec<String>,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = self.profiles_client()?.set_valid_fields(fields).await?;
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn save_profile_file(
        &self,
        uid: ProfileId,
        data: String,
    ) -> anyhow::Result<MutationOutcome<()>> {
        let report = match self.profiles_client()?.save_file(uid, data).await {
            Ok(report) => report,
            Err(error) => {
                self.inner
                    .ui_sink
                    .state_changed(StateChanged::RuntimeTransformDiagnostics);
                return Err(error.into());
            }
        };
        self.refresh_profiles();
        Ok(self.after_commit(&report).await)
    }

    pub async fn create_profile(
        &self,
        request: NewProfileRequest,
        initial_file: Option<String>,
    ) -> anyhow::Result<MutationOutcome<ProfileId>> {
        let profiles = self.profiles_client()?;
        let is_config = matches!(request.definition, ProfileDefinition::Config { .. });
        let mut outcome = self.add_profile(request, initial_file).await?;
        if is_config {
            let uid = outcome.value().clone();
            outcome =
                outcome.append_commit_result(self.try_auto_activate_if_none(profiles, uid).await);
        }
        Ok(outcome)
    }

    pub async fn import_profile_with_transform(
        &self,
        url: url::Url,
        name: Option<String>,
        patch: Option<RemoteProfileOptionsPatch>,
        transform: Option<TransformKind>,
        folder: Option<FolderId>,
    ) -> anyhow::Result<MutationOutcome<ProfileId>> {
        let profiles = self.profiles_client()?;
        let update_interval_explicit = patch
            .as_ref()
            .and_then(|patch| patch.update_interval_minutes)
            .is_some();
        let (name, custom_name) = match name {
            Some(name) if !name.trim().is_empty() => (name, true),
            _ => (crate::profile_import::url_derived_name(&url), false),
        };
        let mut options = RemoteProfileOptions::default();
        if let Some(patch) = patch {
            options.apply(patch);
        }
        let report = profiles
            .import_with_transform(
                url,
                transform,
                ProfileMetadata {
                    name,
                    desc: None,
                    custom_name,
                },
                options,
                update_interval_explicit,
                folder,
            )
            .await?;
        let created = report
            .created
            .clone()
            .ok_or_else(|| anyhow!("profile import committed without a created uid"))?;
        self.refresh_profiles();
        let outcome = MutationOutcome::from_parts(
            created.clone(),
            self.collect_post_commit_degradations(&report).await,
        )
        .with_commit(report.receipt.clone());
        if transform.is_some() {
            return Ok(outcome);
        }
        Ok(outcome.append_commit_result(self.try_auto_activate_if_none(profiles, created).await))
    }

    pub async fn read_profile_file(&self, uid: ProfileId) -> anyhow::Result<String> {
        let snapshot = self.profiles_client()?.snapshot();
        let item = snapshot
            .items
            .get(&uid)
            .ok_or(ProfilesError::ProfileNotFound(uid))?;
        let source = item
            .definition
            .source()
            .ok_or(ProfilesError::ProfileHasNoFile)?;
        crate::state::profiles::ports::ProfileFsPort::read(
            self.inner.profile_fs.as_ref(),
            &source.materialized().file,
        )
    }

    pub async fn get_profile_materialized_path(
        &self,
        uid: ProfileId,
    ) -> anyhow::Result<std::path::PathBuf> {
        let snapshot = self.profiles_client()?.snapshot();
        let item = snapshot
            .items
            .get(&uid)
            .ok_or(ProfilesError::ProfileNotFound(uid))?;
        let source = item
            .definition
            .source()
            .ok_or(ProfilesError::ProfileHasNoFile)?;
        self.inner
            .profile_paths
            .resolve_path(&source.materialized().file)
            .map_err(Into::into)
    }
}

/// The real owner category is retained even for legacy source errors which
/// cannot supply a more specific upstream cause. The desktop keeps its existing
/// diagnostic message; a future remote registry must project its own redaction.
pub fn auto_activation_failure_degradation(
    profile: ProfileId,
    error: &ProfilesError,
) -> Degradation {
    tracing::warn!(%error, "profile auto-activation failed after commit; retaining committed profile id");
    Degradation {
        phase: DegradationPhase::SystemEffect,
        reason: DegradationReason::ProfileAutoActivationFailed {
            profile,
            cause: Box::new(error.typed_failure()),
        },
        message: error.to_string(),
        retryable: true,
    }
}

/// Structured domain failures for declarative script transform option queries and mutations.
#[derive(Debug, Clone, PartialEq, thiserror::Error, serde::Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScriptOptionsError {
    #[error("profile '{profile_id}' is not a script transform")]
    NotScriptTransform { profile_id: String },
    #[error("script transform '{profile_id}' does not declare configurable options")]
    NoDeclarativeManifest { profile_id: String },
    #[error("script transform '{profile_id}' has an invalid manifest: {reason}")]
    ManifestInvalid { profile_id: String, reason: String },
    #[error(transparent)]
    ValidationFailed(#[from] chimera_config::script_transform::ScriptOptionsValidationError),
}
impl ChimeraClient {
    pub fn script_storage(&self) -> Option<&Arc<crate::script_storage::ScriptStorage>> {
        self.inner.script_storage.as_ref()
    }

    fn require_script_storage(&self) -> anyhow::Result<&Arc<crate::script_storage::ScriptStorage>> {
        self.inner.script_storage.as_ref().ok_or_else(|| {
            chimera_config::script_storage::ScriptStorageError::Backend {
                message: "script storage is not configured".to_owned(),
            }
            .into()
        })
    }

    fn ensure_transform_profile_exists(&self, transform_id: &ProfileId) -> anyhow::Result<()> {
        let snapshot = self.profiles_client()?.snapshot();
        let Some(item) = snapshot.items.get(transform_id) else {
            return Err(ProfilesError::ProfileNotFound(transform_id.clone()).into());
        };
        if !matches!(item.definition, ProfileDefinition::Transform { .. }) {
            return Err(
                chimera_config::script_storage::ScriptStorageError::InvalidProfileId {
                    profile_id: transform_id.0.clone(),
                    reason: "profile is not a transform profile".to_owned(),
                }
                .into(),
            );
        }
        Ok(())
    }

    fn ensure_target_config_profile_exists(
        &self,
        scope: &chimera_config::script_storage::ScriptStorageScope,
    ) -> anyhow::Result<()> {
        if let chimera_config::script_storage::ScriptStorageScope::Profile { target_profile_id } =
            scope
        {
            let snapshot = self.profiles_client()?.snapshot();
            let Some(item) = snapshot.items.get(target_profile_id) else {
                return Err(ProfilesError::ProfileNotFound(target_profile_id.clone()).into());
            };
            if !matches!(item.definition, ProfileDefinition::Config { .. }) {
                return Err(
                    chimera_config::script_storage::ScriptStorageError::InvalidProfileId {
                        profile_id: target_profile_id.0.clone(),
                        reason: "target profile is not a config profile".to_owned(),
                    }
                    .into(),
                );
            }
        }
        Ok(())
    }

    pub fn list_script_storage_items(
        &self,
        transform_id: &ProfileId,
        scope: Option<&chimera_config::script_storage::ScriptStorageScope>,
    ) -> anyhow::Result<chimera_config::script_storage::ScriptStorageList> {
        self.ensure_transform_profile_exists(transform_id)?;
        let store = self.require_script_storage()?;
        Ok(store.list_items(transform_id, scope)?)
    }

    async fn notify_script_storage_changed(&self, previous_revision: u64, current_revision: u64) {
        if current_revision > previous_revision {
            // The source command waits for its round without forcing a manual retry.
            let result = match self.runtime_reconciler() {
                Ok(owner) => match owner.script_storage_committed(current_revision).await {
                    Ok(()) => {
                        let _ = owner.script_storage_settled(current_revision).await;
                        Ok(())
                    }
                    Err(error) => Err(error),
                },
                Err(error) => Err(error),
            };
            if let Err(error) = result {
                tracing::warn!(%error, current_revision, "script storage committed but runtime refresh failed");
            }
        }
    }

    pub async fn set_script_storage_item(
        &self,
        transform_id: &ProfileId,
        key: &str,
        value: &serde_json::Value,
        scope: Option<chimera_config::script_storage::ScriptStorageScope>,
    ) -> anyhow::Result<chimera_config::script_storage::ScriptStorageUsage> {
        use chimera_config::script_storage::{
            ScriptStoragePort as _, ScriptStorageScope, StorageAccessMode,
        };
        self.ensure_transform_profile_exists(transform_id)?;
        let resolved_scope = scope.unwrap_or(ScriptStorageScope::Script);
        self.ensure_target_config_profile_exists(&resolved_scope)?;
        let store = self.require_script_storage()?;
        let before = store.current_revision();
        store.set(
            transform_id,
            &resolved_scope,
            key,
            value,
            StorageAccessMode::ReadWrite,
        )?;
        let usage = store.usage(transform_id)?;
        let after = store.current_revision();
        self.notify_script_storage_changed(before, after).await;
        Ok(usage)
    }

    pub async fn delete_script_storage_item(
        &self,
        transform_id: &ProfileId,
        key: &str,
        scope: Option<chimera_config::script_storage::ScriptStorageScope>,
    ) -> anyhow::Result<chimera_config::script_storage::ScriptStorageUsage> {
        use chimera_config::script_storage::{
            ScriptStoragePort as _, ScriptStorageScope, StorageAccessMode,
        };
        self.ensure_transform_profile_exists(transform_id)?;
        let resolved_scope = scope.unwrap_or(ScriptStorageScope::Script);
        let store = self.require_script_storage()?;
        let before = store.current_revision();
        store.delete(
            transform_id,
            &resolved_scope,
            key,
            StorageAccessMode::ReadWrite,
        )?;
        let usage = store.usage(transform_id)?;
        let after = store.current_revision();
        self.notify_script_storage_changed(before, after).await;
        Ok(usage)
    }

    pub async fn clear_script_storage(
        &self,
        transform_id: &ProfileId,
        scope: Option<chimera_config::script_storage::ScriptStorageScope>,
    ) -> anyhow::Result<chimera_config::script_storage::ScriptStorageUsage> {
        use chimera_config::script_storage::{ScriptStoragePort as _, StorageAccessMode};
        self.ensure_transform_profile_exists(transform_id)?;
        let store = self.require_script_storage()?;
        let before = store.current_revision();
        match scope {
            Some(resolved_scope) => {
                store.clear(transform_id, &resolved_scope, StorageAccessMode::ReadWrite)?;
            }
            None => {
                store.clear_transform(transform_id)?;
            }
        }
        let usage = store.usage(transform_id)?;
        let after = store.current_revision();
        self.notify_script_storage_changed(before, after).await;
        Ok(usage)
    }

    fn read_script_transform_entry(
        &self,
        transform_id: &ProfileId,
    ) -> anyhow::Result<(
        chimera_config::profile::ScriptRuntime,
        std::collections::BTreeMap<String, serde_json::Value>,
        String,
    )> {
        use chimera_config::profile::TransformDefinition;

        let snapshot = self.profiles_client()?.snapshot();
        let Some(item) = snapshot.items.get(transform_id) else {
            return Err(ProfilesError::ProfileNotFound(transform_id.clone()).into());
        };
        let ProfileDefinition::Transform {
            transform: TransformDefinition::Script(script),
        } = &item.definition
        else {
            return Err(ScriptOptionsError::NotScriptTransform {
                profile_id: transform_id.0.clone(),
            }
            .into());
        };
        let source_code = self
            .inner
            .profile_fs
            .read(&script.source.materialized().file)?;
        Ok((script.runtime, script.options.clone(), source_code))
    }

    pub async fn get_script_transform_options(
        &self,
        transform_id: &ProfileId,
    ) -> anyhow::Result<chimera_config::script_transform::ScriptTransformOptionsSnapshot> {
        use chimera_config::script_transform::{
            ScriptTransformOptionsSnapshot, resolve_script_options,
        };

        let (runtime, saved_values, source_code) =
            self.read_script_transform_entry(transform_id)?;
        match self
            .inner
            .runtime_build
            .as_ref()
            .ok_or_else(|| anyhow!("runtime build service is unavailable"))?
            .extract_script_manifest(runtime, source_code)
            .await
        {
            Ok(Some(manifest)) => {
                let effective_values = resolve_script_options(&manifest, &saved_values);
                Ok(ScriptTransformOptionsSnapshot {
                    manifest: Some(manifest),
                    saved_values,
                    effective_values,
                    schema_error: None,
                })
            }
            Ok(None) => Ok(ScriptTransformOptionsSnapshot {
                manifest: None,
                saved_values,
                effective_values: Default::default(),
                schema_error: None,
            }),
            Err(error) => {
                tracing::debug!(
                    transform_id = %transform_id,
                    %error,
                    "declarative script manifest extraction failed"
                );
                Ok(ScriptTransformOptionsSnapshot {
                    manifest: None,
                    saved_values,
                    effective_values: Default::default(),
                    schema_error: Some(error),
                })
            }
        }
    }

    pub async fn set_script_transform_options(
        &self,
        transform_id: &ProfileId,
        options: std::collections::BTreeMap<String, serde_json::Value>,
    ) -> anyhow::Result<chimera_config::script_transform::ScriptTransformOptionsSnapshot> {
        use chimera_config::script_transform::{
            ScriptTransformOptionsSnapshot, redact_secret_options, resolve_script_options,
            validate_script_options,
        };

        let expected_version = *self
            .profiles_client()?
            .snapshot_handle()
            .load()
            .version
            .as_ref();
        let (runtime, _saved, source_code) = self.read_script_transform_entry(transform_id)?;
        let manifest = match self
            .inner
            .runtime_build
            .as_ref()
            .ok_or_else(|| anyhow!("runtime build service is unavailable"))?
            .extract_script_manifest(runtime, source_code)
            .await
        {
            Ok(Some(manifest)) => manifest,
            Ok(None) => {
                return Err(ScriptOptionsError::NoDeclarativeManifest {
                    profile_id: transform_id.0.clone(),
                }
                .into());
            }
            Err(reason) => {
                return Err(ScriptOptionsError::ManifestInvalid {
                    profile_id: transform_id.0.clone(),
                    reason,
                }
                .into());
            }
        };

        validate_script_options(&manifest, &options).map_err(ScriptOptionsError::from)?;

        let Some(report) = self
            .profiles_client()?
            .set_script_options(
                transform_id.clone(),
                options.clone(),
                Some(expected_version),
            )
            .await?
        else {
            return Err(ScriptOptionsError::NotScriptTransform {
                profile_id: transform_id.0.clone(),
            }
            .into());
        };

        let redacted = redact_secret_options(&manifest, &options);
        tracing::debug!(
            transform_id = %transform_id,
            options = ?redacted,
            "persisted declarative script transform options"
        );

        let _ = self.after_commit(&report).await;
        let effective_values = resolve_script_options(&manifest, &options);
        Ok(ScriptTransformOptionsSnapshot {
            manifest: Some(manifest),
            saved_values: options,
            effective_values,
            schema_error: None,
        })
    }

    pub async fn reset_script_transform_options(
        &self,
        transform_id: &ProfileId,
    ) -> anyhow::Result<chimera_config::script_transform::ScriptTransformOptionsSnapshot> {
        let Some(report) = self
            .profiles_client()?
            .set_script_options(transform_id.clone(), Default::default(), None)
            .await?
        else {
            return Err(ScriptOptionsError::NotScriptTransform {
                profile_id: transform_id.0.clone(),
            }
            .into());
        };

        tracing::debug!(
            transform_id = %transform_id,
            "reset declarative script transform options to defaults"
        );

        let _ = self.after_commit(&report).await;
        self.get_script_transform_options(transform_id).await
    }
}
