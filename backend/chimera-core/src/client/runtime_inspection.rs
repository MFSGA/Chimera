//! Read-only projections of a live runtime build or a kept candidate.

use super::{core_lifecycle::ports::CoreLifecyclePort, runtime::RuntimeSnapshot};
use crate::actor_v2::CoreClient;
use chimera_runtime_values::{candidate::CandidateSnapshotId, runtime_error::RuntimeError};
use std::{borrow::Cow, sync::Arc};

use chimera_config::{
    redact::redact_config,
    runtime::{
        executor::{PipelineHalt, StepLog, StepLogEntry, StepLogLevel},
        snapshot::{
            BuiltinStepKind, ConfigSnapshot, ConfigSnapshotsBuilder, OperatorTag,
            SnapshotBuildError, SnapshotDiffHunk, StoredConfigSnapshotsGraph,
            changed_fields_between, persistence::CandidateArchive,
        },
        value::ConfigValue,
    },
};
use chimera_ipc::api::{core::v2::CoreEffectiveConfig, status::ConfigRevisionInfo};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct RuntimeInspectionData {
    pub graph: StoredConfigSnapshotsGraph,
    /// The node that owns the built YAML, not an arbitrary terminal branch.
    pub final_node: u32,
    pub step_logs: Vec<StepLog>,
}

impl RuntimeInspectionData {
    /// Empty root used by explicit compatibility constructors and tests that
    /// do not carry a RuntimeExecutor graph.
    pub fn bare() -> Self {
        let config = ConfigValue::try_from(serde_json::json!({}))
            .expect("empty JSON object is a valid runtime config value");
        let graph = ConfigSnapshotsBuilder::new_root(Arc::new(config), OperatorTag::BareRoot)
            .build_stored()
            .expect("bare runtime inspection graph must build");
        Self {
            final_node: graph.root_id,
            graph,
            step_logs: Vec::new(),
        }
    }
}

/// The core's actual reported configuration, attached as a virtual child of
/// the final build node without changing the immutable pipeline graph.
#[derive(Debug, Clone)]
pub struct EffectiveInspection {
    pub config: serde_json::Value,
    pub revision: ConfigRevisionInfo,
    pub parent: u32,
    pub tag: OperatorTag,
    pub changed_fields: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct RuntimeInspection {
    pub snapshot_id: String,
    /// Whether the selected build matches the currently active core receipt.
    pub applied: bool,
    /// An active matching receipt exists but the host cannot yet supply its document.
    pub effective_pending: bool,
    pub effective_revision: Option<ConfigRevisionInfo>,
    pub revision: String,
    pub target_core: String,
    pub root_id: u32,
    pub final_id: u32,
    pub nodes: Vec<RuntimeInspectionNode>,
}

/// A candidate kept after a failed change, as the inspection viewer shows it.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct CandidateInspection {
    /// `snapshot_id` is the candidate's ID; `final_id` is its built document,
    /// or the last step a stopped build completed.
    pub inspection: RuntimeInspection,
    /// Which step a stopped build could not run, which has no node, and
    /// why. `None` when the build finished.
    pub halted: Option<PipelineHalt>,
    pub stage: CandidateStage,
}

/// How far a kept candidate got; the error that names it says what failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum CandidateStage {
    /// The build of a change that did not take effect.
    Built,
    /// The core accepted it in a check, but the source commit or the
    /// subsequent file processing did not finish.
    Prechecked,
    /// It took effect, but the files derived from it were not published.
    AppliedUnpublished,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct RuntimeInspectionNode {
    pub id: u32,
    pub tag: chimera_config::runtime::snapshot::OperatorTag,
    pub next: Vec<u32>,
    pub has_logs: bool,
    /// Highest severity of the recorded step logs, matching the upstream DTO.
    pub max_log_level: Option<StepLogLevel>,
    /// None means unchanged or no comparison baseline (including independent roots).
    pub changed_fields: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct RuntimeInspectionContent {
    pub yaml: String,
    pub diff: Option<RuntimeInspectionDiff>,
    pub logs: Vec<StepLogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct RuntimeInspectionDiff {
    pub parent_id: u32,
    pub hunks: Vec<SnapshotDiffHunk>,
}

impl RuntimeInspectionData {
    /// Build the core-reported view against the immutable promoted graph.
    /// The caller authenticates host, generation, and applied revision before
    /// invoking this pure projection; no I/O or actor state lives here.
    pub fn effective_config(
        &self,
        effective: CoreEffectiveConfig,
    ) -> anyhow::Result<EffectiveInspection> {
        let yaml: serde_yaml::Value = serde_yaml::from_str(&effective.config)?;
        let config = serde_json::to_value(yaml)?;
        let parent = self.final_node;
        let parent_node = self
            .graph
            .nodes
            .get(parent as usize)
            .ok_or_else(|| anyhow::anyhow!("runtime final node is missing"))?;
        let selected_profile_id = match &parent_node.tag {
            OperatorTag::BuiltinStep {
                selected_profile_id,
                ..
            }
            | OperatorTag::BuiltinTransform {
                selected_profile_id,
                ..
            } => selected_profile_id.clone(),
            _ => None,
        };
        // Compare unredacted values so paths changed only under a secret are
        // retained, while the final API response always redacts values.
        let parent_config = self.graph.restore(parent)?;
        let changed_fields = changed_fields_between(&parent_config, &config)
            .map(|fields| fields.into_iter().collect());
        Ok(EffectiveInspection {
            config,
            revision: effective.revision,
            parent,
            tag: OperatorTag::BuiltinStep {
                selected_profile_id,
                step: BuiltinStepKind::CoreController,
            },
            changed_fields,
        })
    }

    fn inspection_view<'a>(
        &'a self,
        inspection_id: &'a str,
        revision: &'a str,
        target_core: &'a str,
        effective: Option<&'a EffectiveInspection>,
        bound_revision: Option<ConfigRevisionInfo>,
    ) -> InspectionView<'a> {
        InspectionView {
            inspection_id,
            revision: Cow::Borrowed(revision),
            target_core: Cow::Borrowed(target_core),
            graph: &self.graph,
            final_id: self.final_node,
            step_logs: &self.step_logs,
            bound_revision,
            effective,
            origin: GraphOrigin::Recorded,
        }
    }

    pub fn inspection_summary(
        &self,
        inspection_id: &str,
        revision: &str,
        target_core: &str,
        effective: Option<&EffectiveInspection>,
        bound_revision: Option<ConfigRevisionInfo>,
    ) -> RuntimeInspection {
        self.inspection_view(
            inspection_id,
            revision,
            target_core,
            effective,
            bound_revision,
        )
        .inspection_summary()
    }

    pub fn inspection_content(
        &self,
        inspection_id: &str,
        effective: Option<&EffectiveInspection>,
        snapshot_id: &str,
        node_id: u32,
    ) -> anyhow::Result<RuntimeInspectionContent> {
        self.inspection_view(inspection_id, "", "", effective, None)
            .inspection_content(snapshot_id, node_id)
    }
}

/// Where a viewed graph came from, which decides what a failed replay means.
#[derive(Debug, Clone, Copy)]
enum GraphOrigin {
    /// Recorded by this process's executor, which checked every replay.
    Recorded,
    /// Decoded from a kept candidate: a node that does not replay means the
    /// kept copy is no longer usable.
    Archived,
}

/// The projections' borrowed input, shared by live builds and kept candidates.
struct InspectionView<'a> {
    inspection_id: &'a str,
    revision: Cow<'a, str>,
    target_core: Cow<'a, str>,
    graph: &'a StoredConfigSnapshotsGraph,
    final_id: u32,
    step_logs: &'a [StepLog],
    bound_revision: Option<ConfigRevisionInfo>,
    effective: Option<&'a EffectiveInspection>,
    origin: GraphOrigin,
}

impl<'a> InspectionView<'a> {
    fn candidate(id: &'a str, archive: &'a CandidateArchive) -> Self {
        Self {
            inspection_id: id,
            revision: Cow::Owned(archive.revision.to_string()),
            target_core: Cow::Owned(archive.target_core.to_string()),
            graph: &archive.graph,
            final_id: archive.final_node,
            step_logs: &archive.step_logs,
            bound_revision: None,
            effective: None,
            origin: GraphOrigin::Archived,
        }
    }

    fn replayed<T>(&self, result: Result<T, SnapshotBuildError>) -> anyhow::Result<T> {
        match self.origin {
            GraphOrigin::Recorded => Ok(result?),
            GraphOrigin::Archived => {
                result.map_err(|_| RuntimeError::RuntimeSnapshotChanged.into())
            }
        }
    }

    fn max_log_level(&self, tag: &OperatorTag) -> Option<StepLogLevel> {
        let key = tag.node_key();
        self.step_logs
            .iter()
            .filter(|log| log.key == key)
            .flat_map(|log| &log.entries)
            .map(|entry| entry.level)
            .max()
    }

    fn inspection_summary(&self) -> RuntimeInspection {
        let effective = self.effective;
        let bound_revision = self.bound_revision.clone();
        let mut nodes: Vec<_> = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .map(|(id, node)| {
                let max_log_level = self.max_log_level(&node.tag);
                RuntimeInspectionNode {
                    id: id as u32,
                    has_logs: max_log_level.is_some(),
                    max_log_level,
                    tag: node.tag.clone(),
                    next: node.next.clone().unwrap_or_default(),
                    changed_fields: node
                        .changed_fields
                        .as_ref()
                        .map(|fields| fields.iter().cloned().collect()),
                }
            })
            .collect();
        if let Some(effective) = effective {
            let id = nodes.len() as u32;
            if let Some(final_node) = nodes.get_mut(effective.parent as usize) {
                final_node.next.push(id);
            }
            nodes.push(RuntimeInspectionNode {
                id,
                tag: effective.tag.clone(),
                next: Vec::new(),
                has_logs: false,
                max_log_level: None,
                changed_fields: effective.changed_fields.clone(),
            });
        }
        RuntimeInspection {
            snapshot_id: self.inspection_id.to_owned(),
            applied: bound_revision.is_some() && effective.is_some(),
            effective_pending: bound_revision.is_some() && effective.is_none(),
            effective_revision: effective
                .map(|effective| effective.revision.clone())
                .or(bound_revision),
            revision: self.revision.to_string(),
            target_core: self.target_core.to_string(),
            root_id: self.graph.root_id,
            final_id: self.final_id,
            nodes,
        }
    }

    fn inspection_content(
        &self,
        snapshot_id: &str,
        node_id: u32,
    ) -> anyhow::Result<RuntimeInspectionContent> {
        let effective = self.effective;
        anyhow::ensure!(
            self.inspection_id == snapshot_id,
            RuntimeError::RuntimeSnapshotChanged
        );
        let (tag, config, parent) = match effective {
            Some(effective) if node_id as usize == self.graph.nodes.len() => (
                &effective.tag,
                effective.config.clone(),
                Some((
                    effective.parent,
                    self.replayed(self.graph.restore(effective.parent))?,
                )),
            ),
            _ => {
                let node = self
                    .graph
                    .nodes
                    .get(node_id as usize)
                    .ok_or(RuntimeError::RuntimeNodeNotFound { node_id })?;
                let (config, parent) = self.replayed(self.graph.restore_with_parent(node_id))?;
                (&node.tag, config, parent)
            }
        };
        // Match ref: restore the selected node only when requested. Redact
        // both sides before producing YAML and a human-readable diff.
        let yaml = serde_yaml::to_string(&redact_config(config))?;
        let key = tag.node_key();
        Ok(RuntimeInspectionContent {
            diff: parent
                .map(|(parent_id, parent)| -> anyhow::Result<_> {
                    Ok(RuntimeInspectionDiff {
                        parent_id,
                        hunks: ConfigSnapshot::new_unchanged(redact_config(parent))
                            .diff_yaml_to(&yaml)?,
                    })
                })
                .transpose()?,
            yaml,
            logs: self
                .step_logs
                .iter()
                .filter(|log| log.key == key)
                .flat_map(|log| log.entries.iter().cloned())
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_graph_reports_one_root_and_rejects_stale_snapshot_ids() {
        let data = RuntimeInspectionData::bare();
        let summary = data.inspection_summary("snapshot-1", "12", "mihomo", None, None);
        assert_eq!(summary.snapshot_id, "snapshot-1");
        assert_eq!(summary.root_id, summary.final_id);
        assert_eq!(summary.nodes.len(), 1);
        assert!(!summary.applied);
        assert!(!summary.effective_pending);
        assert_eq!(summary.nodes[0].tag, OperatorTag::BareRoot);

        let node = data
            .inspection_content("snapshot-1", None, "snapshot-1", 0)
            .unwrap();
        assert!(node.logs.is_empty());
        assert!(node.diff.is_none());
        let replaced = data
            .inspection_content("snapshot-1", None, "replaced", 0)
            .unwrap_err();
        assert!(matches!(
            replaced.downcast_ref::<chimera_contracts::runtime_error::RuntimeError>(),
            Some(chimera_contracts::runtime_error::RuntimeError::RuntimeSnapshotChanged)
        ));
        let missing = data
            .inspection_content("snapshot-1", None, "snapshot-1", 42)
            .unwrap_err();
        assert!(matches!(
            missing.downcast_ref::<chimera_contracts::runtime_error::RuntimeError>(),
            Some(
                chimera_contracts::runtime_error::RuntimeError::RuntimeNodeNotFound { node_id: 42 }
            )
        ));
    }

    /// Source configs are independent of the inspector. This checks that a
    /// stored delta is replayed only on request, that the summary reports its
    /// unredacted changed paths, and that both YAML and diff redact secrets.
    #[test]
    fn stored_delta_inspection_replays_and_redacts_config_and_parent_diff() {
        use chimera_config::runtime::snapshot::{KeyframePolicy, SnapshotPayload};

        let input = serde_json::json!({
            "mode": "rule",
            "secret": "old-secret",
            "proxies": ["a", "b"],
            "rules": ["MATCH,DIRECT"],
        });
        let expected = serde_json::json!({
            "mode": "global",
            "secret": "new-secret",
            "proxies": ["a", "b"],
            "rules": ["MATCH,DIRECT"],
        });
        let mut builder = ConfigSnapshotsBuilder::new_root_with_keyframe_policy(
            Arc::new(ConfigValue::try_from(input).unwrap()),
            OperatorTag::BareRoot,
            KeyframePolicy {
                delta_to_full_ratio: 10.0,
            },
        );
        let tag = OperatorTag::BuiltinStep {
            selected_profile_id: None,
            step: BuiltinStepKind::Finalizing,
        };
        builder
            .push(
                tag.clone(),
                Arc::new(ConfigValue::try_from(expected).unwrap()),
            )
            .unwrap();
        let (graph, final_node) = builder.build_stored_with_current().unwrap();
        assert!(matches!(
            graph.nodes[final_node as usize].snapshot.payload,
            SnapshotPayload::Delta(_)
        ));

        let data = RuntimeInspectionData {
            graph,
            final_node,
            step_logs: vec![StepLog {
                key: tag.node_key(),
                entries: vec![StepLogEntry::new(StepLogLevel::Info, "generated")],
            }],
        };
        let summary = data.inspection_summary("version-3", "3", "mihomo", None, None);
        assert_eq!(summary.final_id, final_node);
        let changed = summary.nodes[final_node as usize]
            .changed_fields
            .as_ref()
            .unwrap();
        assert!(changed.contains(&"secret".to_owned()));
        assert!(changed.contains(&"mode".to_owned()));

        let content = data
            .inspection_content("version-3", None, "version-3", final_node)
            .unwrap();
        let parsed: serde_json::Value = serde_yaml::from_str(&content.yaml).unwrap();
        assert_eq!(parsed["mode"], "global");
        assert_eq!(parsed["secret"], "<redacted>");
        assert_eq!(content.logs[0].message, "generated");
        assert_eq!(content.diff.as_ref().unwrap().parent_id, 0);
        assert!(!content.diff.as_ref().unwrap().hunks.is_empty());
        assert!(!format!("{content:?}").contains("old-secret"));
        assert!(!format!("{content:?}").contains("new-secret"));
    }

    /// A stored graph may be corrupted by a persistence or replay failure.
    /// The inspection API must return an error instead of partial YAML.
    #[test]
    fn invalid_stored_delta_is_not_exposed_as_partial_inspection_yaml() {
        let root = Arc::new(ConfigValue::try_from(serde_json::json!({"mode": "rule"})).unwrap());
        let mut builder = ConfigSnapshotsBuilder::new_root(root.clone(), OperatorTag::BareRoot);
        let invalid_patch = serde_json::from_value(serde_json::json!([
            {"op": "replace", "path": "/mode", "value": "global"},
            {"op": "remove", "path": "/missing"}
        ]))
        .unwrap();
        builder
            .push_delta(
                OperatorTag::BuiltinStep {
                    selected_profile_id: None,
                    step: BuiltinStepKind::Finalizing,
                },
                root,
                invalid_patch,
            )
            .unwrap();
        let (graph, final_node) = builder.build_stored_with_current().unwrap();
        let data = RuntimeInspectionData {
            graph,
            final_node,
            step_logs: Vec::new(),
        };
        assert!(
            data.inspection_content("version-3", None, "version-3", final_node)
                .is_err()
        );
    }

    #[test]
    fn effective_view_keeps_sensitive_changed_paths_but_redacts_values() {
        let root = Arc::new(
            ConfigValue::try_from(serde_json::json!({"mode": "rule", "secret": "old"})).unwrap(),
        );
        let graph = ConfigSnapshotsBuilder::new_root(root, OperatorTag::BareRoot)
            .build_stored()
            .unwrap();
        let data = RuntimeInspectionData {
            final_node: graph.root_id,
            graph,
            step_logs: Vec::new(),
        };
        let effective = data
            .effective_config(CoreEffectiveConfig {
                instance_id: "core-a".into(),
                revision: ConfigRevisionInfo {
                    epoch: 7,
                    generation: 2,
                    source_hash: "source".into(),
                    effective_hash: "effective".into(),
                },
                config: "mode: direct\nsecret: private\n".into(),
            })
            .unwrap();
        let summary = data.inspection_summary(
            "effective-id",
            "12",
            "mihomo",
            Some(&effective),
            Some(effective.revision.clone()),
        );
        assert!(summary.applied);
        assert_eq!(summary.final_id, 0);
        assert_eq!(summary.nodes[0].next, [1]);
        assert_eq!(summary.nodes[1].changed_fields.as_ref().unwrap().len(), 2);

        let content = data
            .inspection_content("effective-id", Some(&effective), "effective-id", 1)
            .unwrap();
        let json: serde_json::Value = serde_yaml::from_str(&content.yaml).unwrap();
        assert_eq!(json["mode"], "direct");
        assert_eq!(json["secret"], "<redacted>");
        assert!(!content.yaml.contains("private"));
        assert!(
            content
                .diff
                .unwrap()
                .hunks
                .iter()
                .flat_map(|hunk| &hunk.lines)
                .all(|line| !line.contains("private") && !line.contains("old"))
        );
    }
}

impl RuntimeSnapshot {
    /// Restore the graph's final node, retaining the executor's JSON semantics.
    pub fn config_json(&self) -> anyhow::Result<serde_json::Value> {
        Ok(self.inspection.graph.restore(self.inspection.final_node)?)
    }

    /// Ref stamps the effective view with the successful apply binding.
    /// Keep a deterministic inspection id for node requests, including the
    /// router generation and process identity to reject retired views.
    pub fn with_effective_config(
        &self,
        effective: CoreEffectiveConfig,
        host: crate::actor_v2::endpoint::ExecutionHost,
        generation: u64,
    ) -> anyhow::Result<Self> {
        let binding = self
            .applied_binding
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("effective snapshot has no successful apply binding"))?;
        anyhow::ensure!(
            binding.revision == effective.revision
                && (binding.host, binding.generation) == (host, generation),
            "effective snapshot does not match the applied build"
        );
        let instance = effective.instance_id.clone();
        let view = self.inspection.effective_config(effective)?;
        let mut snapshot = self.without_effective_config();
        snapshot.inspection_id = format!(
            "{}:effective:{:?}:{}:{}:{}:{}:{}",
            snapshot.inspection_id,
            host,
            generation,
            instance,
            view.revision.epoch,
            view.revision.generation,
            view.revision.effective_hash,
        );
        snapshot.effective = Some(Arc::new(view));
        Ok(snapshot)
    }

    pub fn without_effective_config(&self) -> Self {
        let mut snapshot = self.clone();
        if snapshot.effective.take().is_some() {
            snapshot.inspection_id = nanoid::nanoid!();
        }
        snapshot
    }

    pub fn inspection_summary(
        &self,
        bound_revision: Option<ConfigRevisionInfo>,
    ) -> RuntimeInspection {
        self.inspection.inspection_summary(
            &self.inspection_id,
            &self.revision.get().to_string(),
            &self.target_core.to_string(),
            self.effective.as_deref(),
            bound_revision,
        )
    }

    pub fn inspection_content(
        &self,
        snapshot_id: &str,
        node_id: u32,
    ) -> anyhow::Result<RuntimeInspectionContent> {
        self.inspection.inspection_content(
            &self.inspection_id,
            self.effective.as_deref(),
            snapshot_id,
            node_id,
        )
    }
}

/// Ref's read-only client inspection workflow, using the existing CoreActor
/// and lifecycle receipt owner. No desktop state or second snapshot store.
pub struct RuntimeInspectionReader<'a> {
    core: &'a dyn CoreLifecyclePort,
    core_api: Option<&'a CoreClient>,
    store: Option<Arc<super::runtime::RuntimeSnapshotStore>>,
}

impl<'a> RuntimeInspectionReader<'a> {
    pub fn new(
        core: &'a dyn CoreLifecyclePort,
        core_api: Option<&'a CoreClient>,
        store: Option<Arc<super::runtime::RuntimeSnapshotStore>>,
    ) -> Self {
        Self {
            core,
            core_api,
            store,
        }
    }

    fn promoted(&self) -> Option<Arc<RuntimeSnapshot>> {
        match &self.store {
            Some(store) => store.read().promoted,
            None => self.core.promoted_runtime_snapshot(),
        }
    }
}

/// Ref-first effective-config evidence: two actor-serialized reads must
/// describe the same endpoint generation, running instance and applied
/// revision. A host that changes away and back cannot reuse an old answer.
fn actor_effective_config_matches_receipt(
    receipt: &crate::client::runtime::RuntimeApplyReceipt,
    before: &crate::actor_v2::router::CoreStatusProjection,
    after: &crate::actor_v2::router::CoreStatusProjection,
    effective: &CoreEffectiveConfig,
) -> bool {
    use crate::actor_v2::router::EndpointConnectivity;
    if !matches!(before.connectivity, EndpointConnectivity::Connected)
        || !matches!(after.connectivity, EndpointConnectivity::Connected)
        || before.host != after.host
        || before.generation != after.generation
        || before.snapshot != after.snapshot
    {
        return false;
    }
    let Some(before_status) = &before.snapshot else {
        return false;
    };
    receipt.confirms_projection(before)
        && receipt.confirms_projection(after)
        && before_status.instance_id.as_deref() == Some(effective.instance_id.as_str())
        && effective.revision == receipt.applied_revision
}

impl RuntimeInspectionReader<'_> {
    /// The ref CoreActor owns effective-config reads on production clients.
    /// The legacy port is needed only by injected unit-test clients; those
    /// have no CoreActor and must never fabricate a separate routing owner.
    async fn active_effective_inspection_config(
        &self,
        receipt: &crate::client::runtime::RuntimeApplyReceipt,
    ) -> anyhow::Result<Option<CoreEffectiveConfig>> {
        let Some(core) = self.core_api else {
            return self.core.active_effective_config().await;
        };
        let before = core.refresh_status().await?;
        if !matches!(
            before.connectivity,
            crate::actor_v2::router::EndpointConnectivity::Connected
        ) || !receipt.confirms_projection(&before)
        {
            return Ok(None);
        }
        let Some(effective) = core.effective_config().await? else {
            return Ok(None);
        };
        let after = core.refresh_status().await?;
        Ok(
            actor_effective_config_matches_receipt(receipt, &before, &after, &effective)
                .then_some(effective),
        )
    }

    pub async fn runtime_exists(&self) -> Vec<String> {
        self.promoted()
            .map(|snapshot| snapshot.exists_keys.clone())
            .unwrap_or_default()
    }

    /// Read-only effective recovery; an older host's reply cannot be attached
    /// to a newer build because its full applied revision must match the receipt.
    async fn recover_effective_snapshot(
        &self,
        snapshot: &RuntimeSnapshot,
    ) -> (RuntimeSnapshot, Option<ConfigRevisionInfo>) {
        let active = self.core.active_runtime_receipt().await.ok().flatten();
        let Some(receipt) = active.filter(|receipt| {
            receipt.revision == snapshot.revision
                && receipt.target_core == snapshot.target_core
                && receipt.config_digest
                    == chimera_core_manager::payload_digest(snapshot.product_bytes())
        }) else {
            return (snapshot.without_effective_config(), None);
        };
        let revision = receipt.applied_revision.clone();
        let Some(binding) = receipt.applied_binding() else {
            // An unbound legacy port cannot authenticate a routed effective view.
            return (snapshot.without_effective_config(), Some(revision));
        };
        let mut bound = snapshot.without_effective_config();
        bound.applied_binding = Some(binding.clone());
        let store = self.store.as_deref();
        let effective = self.active_effective_inspection_config(&receipt).await;
        // Even a failed effective query may race another successful apply.
        // Recheck the original receipt before exposing Pending or Ready.
        let latest = self.core.active_runtime_receipt().await.ok().flatten();
        if !latest
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, &receipt))
        {
            return (snapshot.without_effective_config(), None);
        }
        let Ok(Some(effective)) = effective else {
            if let Err(error) = effective {
                tracing::warn!(%error, "failed to read effective inspection config");
            }
            return (bound, Some(revision));
        };
        if effective.revision != revision
            || receipt
                .instance_id
                .as_ref()
                .is_some_and(|id| id != &effective.instance_id)
        {
            return (bound, Some(revision));
        }
        match bound.with_effective_config(effective, binding.host, binding.generation) {
            Ok(view) => {
                if let Some(store) = store {
                    if let Some(cached) = store.effective_inspection(&receipt)
                        && cached.inspection_id == view.inspection_id
                        && cached
                            .effective
                            .as_ref()
                            .zip(view.effective.as_ref())
                            .is_some_and(|(a, b)| a.config == b.config)
                    {
                        return ((*cached).clone(), Some(revision));
                    }
                    if !store.record_effective_inspection(&receipt, Arc::new(view.clone())) {
                        return (snapshot.without_effective_config(), None);
                    }
                }
                (view, Some(revision))
            }
            Err(error) => {
                tracing::warn!(%error, "failed to decode effective inspection config");
                (bound, Some(revision))
            }
        }
    }

    pub async fn inspect_runtime(&self) -> Option<RuntimeInspection> {
        let snapshot = self.promoted()?;
        let (view, binding) = self.recover_effective_snapshot(&snapshot).await;
        Some(view.inspection_summary(binding))
    }

    /// Ref's applied view is the active, successfully inspected build,
    /// not the historical receipt retained only for recovery.
    pub async fn inspect_applied_runtime(&self) -> Option<RuntimeInspection> {
        if let Some(store) = self.store.as_deref() {
            // Observe first so a same-instance reconnection can refresh the
            // binding before an effective inspection is attempted.
            let receipt = self.core.active_runtime_receipt().await.ok().flatten()?;
            let snapshot = receipt.artifact.as_ref()?;
            let (view, binding) = self.recover_effective_snapshot(snapshot).await;
            let binding = binding?;
            let current = self.core.active_runtime_receipt().await.ok().flatten()?;
            let published = store.effective_inspection(&current)?;
            if view.effective.is_none() || published.inspection_id != view.inspection_id {
                return None;
            }
            return Some(published.inspection_summary(Some(binding)));
        }
        // Injected legacy ports do not own the shared snapshot store.
        let receipt = self.core.last_confirmed_runtime_receipt()?;
        let snapshot = receipt.artifact.as_ref()?;
        let (view, binding) = self.recover_effective_snapshot(snapshot).await;
        Some(view.inspection_summary(binding))
    }

    pub async fn inspect_runtime_node(
        &self,
        snapshot_id: &str,
        node_id: u32,
    ) -> anyhow::Result<RuntimeInspectionContent> {
        if let Some(store) = self.store.as_deref() {
            // Raw promoted nodes need no Core request. Effective nodes are
            // selected from the published view, never rebuilt from a reply.
            let snapshot = match store.inspection_snapshot(snapshot_id, None) {
                Some(snapshot) => Some(snapshot),
                None => {
                    let active = self.core.active_runtime_receipt().await.ok().flatten();
                    store.inspection_snapshot(snapshot_id, active.as_ref())
                }
            }
            .ok_or(chimera_contracts::runtime_error::RuntimeError::RuntimeSnapshotChanged)?;
            let snapshot_id = snapshot_id.to_owned();
            return tokio::task::spawn_blocking(move || {
                snapshot.inspection_content(&snapshot_id, node_id)
            })
            .await?;
        }
        let snapshots = [
            self.core.promoted_runtime_snapshot(),
            self.core
                .last_confirmed_runtime_receipt()
                .and_then(|receipt| receipt.artifact.clone()),
        ];
        for snapshot in snapshots.into_iter().flatten() {
            if snapshot.inspection_id == snapshot_id {
                let snapshot_id = snapshot_id.to_owned();
                return tokio::task::spawn_blocking(move || {
                    snapshot.inspection_content(&snapshot_id, node_id)
                })
                .await?;
            }
            // Only an actively verified effective view can satisfy a derived
            // inspection id; stale or replaced reports are rejected.
            if snapshot_id.starts_with(&format!("{}:effective:", snapshot.inspection_id)) {
                let (view, _) = self.recover_effective_snapshot(&snapshot).await;
                if view.inspection_id == snapshot_id {
                    let snapshot_id = snapshot_id.to_owned();
                    return tokio::task::spawn_blocking(move || {
                        view.inspection_content(&snapshot_id, node_id)
                    })
                    .await?;
                }
            }
        }
        Err(chimera_contracts::runtime_error::RuntimeError::RuntimeSnapshotChanged.into())
    }
}

#[cfg(test)]
pub(super) mod reader_tests {
    use super::*;
    use chimera_config::application::ClashCore;
    use chimera_config::{
        profile::ProfileId,
        runtime::{
            executor::{StepLog, StepLogEntry, StepLogLevel},
            snapshot::{BuiltinStepKind, ConfigExecutionRole, ConfigSnapshotsBuilder, OperatorTag},
            value::ConfigValue,
        },
    };
    use chimera_profile_transform::PostProcessingOutput;

    use crate::client::runtime::RuntimeRevisionAllocator;

    pub(in crate::client) fn inspection_data() -> RuntimeInspectionData {
        let graph = ConfigSnapshotsBuilder::new_root(
            Arc::new(ConfigValue::try_from(serde_json::json!({"mode": "rule"})).unwrap()),
            OperatorTag::BareRoot,
        )
        .build_stored()
        .unwrap();
        let key = graph.nodes[0].tag.node_key();
        RuntimeInspectionData {
            final_node: graph.root_id,
            graph,
            step_logs: vec![StepLog {
                key,
                entries: vec![StepLogEntry::new(StepLogLevel::Info, "built")],
            }],
        }
    }

    fn snapshot() -> RuntimeSnapshot {
        RuntimeSnapshot::new_with_transform_output_and_inspection(
            RuntimeRevisionAllocator::default().allocate().unwrap(),
            ClashCore::Mihomo,
            b"mode: rule\n".to_vec(),
            serde_yaml::Mapping::new(),
            PostProcessingOutput::default(),
            inspection_data(),
        )
    }

    pub(in crate::client) async fn a_kept_candidate_projects_like_a_live_build_until_it_is_dropped(
        client: &crate::client::ChimeraClient,
    ) {
        use crate::client::{
            candidate_inspection::CandidateEvidence,
            configuration::{BackgroundChangeOrigin, SourceVersions},
            configuration_observation::ConfigurationStatusSummary,
            reconciler::{plan::Conclusion, status::ReconcilerStatus},
        };
        use crate::state::mutation::ports::OutcomeRecord;

        let mut candidate = snapshot();
        let mut graph = ConfigSnapshotsBuilder::new_root(
            Arc::new(ConfigValue::try_from(serde_json::json!({"mode": "rule"})).unwrap()),
            OperatorTag::BareRoot,
        );
        let tag = OperatorTag::BuiltinStep {
            selected_profile_id: None,
            step: BuiltinStepKind::Defaults,
        };
        graph
            .push(
                tag.clone(),
                Arc::new(ConfigValue::try_from(serde_json::json!({"mode": "global"})).unwrap()),
            )
            .unwrap();
        let (graph, final_node) = graph.build_stored_with_current().unwrap();
        candidate.inspection = Arc::new(RuntimeInspectionData {
            graph,
            final_node,
            step_logs: vec![StepLog {
                key: tag.node_key(),
                entries: vec![StepLogEntry::new(StepLogLevel::Warn, "candidate log")],
            }],
        });
        let id = client
            .candidates()
            .save(CandidateEvidence::of_snapshot(&candidate))
            .await
            .unwrap();
        candidate.inspection_id = id.to_string();
        let expected = serde_json::to_value(candidate.inspection_summary(None)).unwrap();
        let expected_node = serde_json::to_value(
            candidate
                .inspection_content(id.as_str(), final_node)
                .unwrap(),
        )
        .unwrap();

        let inspection = client.inspect_candidate_runtime(&id).await.unwrap();
        assert!(inspection.halted.is_none());
        assert_eq!(
            serde_json::to_value(&inspection.inspection).unwrap(),
            expected
        );
        assert_eq!(inspection.inspection.snapshot_id, id.as_str());
        // A kept candidate is no live snapshot.
        assert!(matches!(
            client
                .inspect_runtime_node(id.as_str(), final_node)
                .await
                .unwrap_err()
                .downcast_ref::<RuntimeError>(),
            Some(RuntimeError::RuntimeSnapshotChanged)
        ));
        let content = client
            .inspect_candidate_node(&id, final_node)
            .await
            .unwrap();
        assert_eq!(serde_json::to_value(&content).unwrap(), expected_node);
        assert!(!content.diff.unwrap().hunks.is_empty());
        assert_eq!(content.logs[0].level, StepLogLevel::Warn);
        assert!(matches!(
            client.inspect_candidate_node(&id, u32::MAX).await,
            Err(RuntimeError::RuntimeNodeNotFound { node_id: u32::MAX })
        ));
        // Secondary surfaces observe only the closed summary. A row is
        // still useful after eviction but must not offer the obsolete ID.
        client.refused_changes().refused(
            BackgroundChangeOrigin::ActionClashMode,
            0,
            0,
            "private refusal".to_owned(),
            id.clone(),
        );
        let mut status = ReconcilerStatus::default();
        status.conclusion = Conclusion::NotInEffect {
            cause: Arc::new(
                RuntimeError::new("private refusal").with_candidate_snapshot_id(id.clone()),
            ),
        };
        let view = |status: &ReconcilerStatus| {
            client.configuration_status_with_candidates(
                status,
                &Default::default(),
                Default::default(),
                SourceVersions {
                    application: 0,
                    clash: 0,
                    profiles: 0,
                    session: 0,
                },
            )
        };
        let original = view(&status);
        assert_eq!(
            original.refused_changes[0].candidate_snapshot_id.as_ref(),
            Some(&id)
        );
        assert_eq!(original.runtime.candidate_snapshot_id.as_ref(), Some(&id));
        let public = serde_json::to_string(&ConfigurationStatusSummary::from(&original)).unwrap();
        assert!(!public.contains(id.as_str()));
        assert!(!public.contains("private refusal"));
        status.begin(crate::client::reconciler::mailbox::test_operation_id(7));
        let in_progress = view(&status);
        assert!(in_progress.runtime.candidate_snapshot_id.is_none());
        assert!(in_progress.runtime.message.is_none());
        let mut evictions = client.subscribe_candidate_evictions();
        for _ in 0..8 {
            client
                .candidates()
                .save(CandidateEvidence::of_snapshot(&candidate))
                .await
                .unwrap();
        }
        assert!(evictions.has_changed().unwrap());
        evictions.borrow_and_update();
        let evicted = view(&status);
        assert!(evicted.event_seq > in_progress.event_seq);
        assert_eq!(evicted.refused_changes[0].message, "private refusal");
        assert!(evicted.refused_changes[0].candidate_snapshot_id.is_none());
        assert!(matches!(
            client.inspect_candidate_node(&id, final_node).await,
            Err(RuntimeError::RuntimeSnapshotChanged)
        ));
        let id = client
            .candidates()
            .save(CandidateEvidence::of_snapshot(&candidate))
            .await
            .unwrap();
        client.close_candidates();
        assert!(
            client
                .candidates()
                .save(CandidateEvidence::of_snapshot(&candidate))
                .await
                .is_none()
        );
        client.release_candidates();
        assert!(matches!(
            client.inspect_candidate_runtime(&id).await,
            Err(RuntimeError::RuntimeSnapshotChanged)
        ));
    }

    #[test]
    fn a_kept_node_that_no_longer_replays_reads_as_changed() {
        use chimera_config::runtime::snapshot::persistence::CandidateArchive;
        let data = inspection_data();
        let mut graph = data.graph.clone();
        // A node whose delta cannot replay: its parent link is gone.
        graph.nodes.push(graph.nodes[0].clone());
        let archive = CandidateArchive {
            format_version: 1,
            revision: 1,
            target_core: ClashCore::default(),
            graph,
            final_node: 0,
            step_logs: Vec::new(),
            halted: Some(PipelineHalt {
                step: None,
                reason: "stopped".into(),
            }),
        };
        let view = InspectionView::candidate("id", &archive);
        assert!(matches!(
            view.replayed(Err::<(), _>(SnapshotBuildError::MissingRoot { root_id: 1 })),
            Err(error) if matches!(error.downcast_ref::<RuntimeError>(), Some(RuntimeError::RuntimeSnapshotChanged))
        ));
        assert_eq!(view.inspection_summary().final_id, 0);
    }

    #[test]
    fn actor_effective_inspection_requires_matching_host_generation_and_revision() {
        use crate::actor_v2::{
            endpoint::{CoreStatusSnapshot, ExecutionHost},
            router::{CoreStatusProjection, EndpointConnectivity},
        };
        use chimera_ipc::api::status::{CoreStateDetail, RevisionIdInfo};

        let mut receipt = crate::client::ports::test_runtime_receipt(Default::default());
        receipt.controller_generation = Some(7);
        let projection = CoreStatusProjection {
            host: ExecutionHost::Local,
            generation: 7,
            connectivity: EndpointConnectivity::Connected,
            snapshot: Some(CoreStatusSnapshot {
                instance_id: Some("running-instance".into()),
                controller: None,
                state: Some(CoreStateDetail::Running {
                    epoch: receipt.applied_revision.epoch,
                    pid: 42,
                }),
                state_changed_at: 12,
                revision: Some(RevisionIdInfo {
                    epoch: receipt.applied_revision.epoch,
                    generation: receipt.applied_revision.generation,
                    effective_hash: receipt.applied_revision.effective_hash.clone(),
                }),
                source_hash: Some(receipt.applied_revision.source_hash.clone()),
                healthy: Some(true),
                applied_kind: None,
            }),
        };
        let effective = CoreEffectiveConfig {
            instance_id: "running-instance".into(),
            revision: receipt.applied_revision.clone(),
            config: "mode: rule\n".into(),
        };
        assert!(actor_effective_config_matches_receipt(
            &receipt,
            &projection,
            &projection,
            &effective
        ));

        let mut after_handoff = projection.clone();
        after_handoff.generation += 1;
        assert!(!actor_effective_config_matches_receipt(
            &receipt,
            &projection,
            &after_handoff,
            &effective
        ));
        let mut after_reconcile = projection.clone();
        after_reconcile.snapshot.as_mut().unwrap().state_changed_at += 1;
        assert!(!actor_effective_config_matches_receipt(
            &receipt,
            &projection,
            &after_reconcile,
            &effective
        ));
        let mut wrong_revision = effective.clone();
        wrong_revision.revision.generation += 1;
        assert!(!actor_effective_config_matches_receipt(
            &receipt,
            &projection,
            &projection,
            &wrong_revision
        ));
        let mut unrelated_instance = effective;
        unrelated_instance.instance_id = "stale-instance".into();
        assert!(!actor_effective_config_matches_receipt(
            &receipt,
            &projection,
            &projection,
            &unrelated_instance
        ));
    }

    #[test]
    fn bare_data_has_a_stable_root() {
        let data = RuntimeInspectionData::bare();
        assert_eq!(data.graph.root_id, 0);
        assert!(matches!(data.graph.nodes[0].tag, OperatorTag::BareRoot));
        assert!(data.step_logs.is_empty());
    }

    #[test]
    fn inspection_projects_metadata_and_selected_content() {
        let snapshot = snapshot();
        let summary = snapshot.inspection_summary(None);
        assert_eq!(summary.root_id, 0);
        assert_eq!(summary.final_id, 0);
        assert!(!summary.applied);
        assert_eq!(summary.revision, "1");
        assert_eq!(summary.nodes.len(), 1);
        assert_eq!(summary.nodes[0].tag, OperatorTag::BareRoot);
        assert_eq!(summary.nodes[0].changed_fields, None);
        assert!(summary.nodes[0].has_logs);
        assert_eq!(summary.nodes[0].max_log_level, Some(StepLogLevel::Info));

        let content = snapshot
            .inspection_content(&summary.snapshot_id, 0)
            .unwrap();
        assert_eq!(
            serde_yaml::from_str::<serde_json::Value>(&content.yaml).unwrap(),
            serde_json::json!({"mode": "rule"})
        );
        assert_eq!(content.logs[0].message, "built");
        assert!(content.diff.is_none());
    }

    #[test]
    fn inspection_reports_the_highest_severity_without_changing_step_logs() {
        let mut snapshot = snapshot();
        Arc::make_mut(&mut snapshot.inspection).step_logs[0]
            .entries
            .extend([
                StepLogEntry::new(StepLogLevel::Log, "trace"),
                StepLogEntry::new(StepLogLevel::Warn, "warning"),
                StepLogEntry::new(StepLogLevel::Error, "failure"),
            ]);
        let summary = snapshot.inspection_summary(Some(ConfigRevisionInfo {
            epoch: 1,
            generation: 1,
            source_hash: "source".into(),
            effective_hash: "effective".into(),
        }));
        assert!(!summary.applied);
        assert!(summary.effective_pending);
        assert_eq!(summary.nodes[0].max_log_level, Some(StepLogLevel::Error));
        assert_eq!(
            snapshot
                .inspection_content(&summary.snapshot_id, 0)
                .unwrap()
                .logs
                .len(),
            4
        );
    }

    #[test]
    fn effective_core_view_is_a_separate_redacted_node_and_rejects_stale_revisions() {
        let mut snapshot = snapshot();
        let parent_config = Arc::new(
            ConfigValue::try_from(serde_json::json!({"mode": "rule", "secret": "old"})).unwrap(),
        );
        let graph = ConfigSnapshotsBuilder::new_root(parent_config, OperatorTag::BareRoot)
            .build_stored()
            .unwrap();
        snapshot.inspection = Arc::new(RuntimeInspectionData {
            final_node: graph.root_id,
            graph,
            step_logs: Vec::new(),
        });
        let effective = CoreEffectiveConfig {
            instance_id: "instance-1".into(),
            revision: ConfigRevisionInfo {
                epoch: 12,
                generation: 7,
                source_hash: "source".into(),
                effective_hash: "effective-v7".into(),
            },
            config: "mode: global\nmmdb: Country.mmdb\nsecret: private\n".into(),
        };
        use crate::actor_v2::{endpoint::ExecutionHost, facade::AppliedConfigBinding};
        let host = ExecutionHost::Local;
        snapshot.applied_binding = Some(AppliedConfigBinding {
            revision: effective.revision.clone(),
            host,
            generation: 3,
        });
        let verified = snapshot
            .with_effective_config(effective.clone(), host, 3)
            .unwrap();
        let again = snapshot
            .with_effective_config(effective.clone(), host, 3)
            .unwrap();
        assert!(
            snapshot
                .with_effective_config(effective.clone(), host, 4)
                .is_err()
        );
        assert!(
            snapshot
                .with_effective_config(effective.clone(), ExecutionHost::Service, 3)
                .is_err()
        );
        assert_eq!(verified.inspection_id, again.inspection_id);
        assert_ne!(verified.inspection_id, snapshot.inspection_id);

        let summary = verified.inspection_summary(Some(effective.revision.clone()));
        assert!(summary.applied);
        assert!(!summary.effective_pending);
        assert_eq!(summary.effective_revision, Some(effective.revision.clone()));
        assert_eq!(summary.final_id, 0);
        assert_eq!(summary.nodes.len(), 2);
        assert_eq!(summary.nodes[0].next, [1]);
        assert_eq!(summary.nodes[1].max_log_level, None);
        assert!(matches!(
            summary.nodes[1].tag,
            OperatorTag::BuiltinStep {
                step: BuiltinStepKind::CoreController,
                ..
            }
        ));
        assert!(
            summary.nodes[1]
                .changed_fields
                .as_ref()
                .unwrap()
                .contains(&"mmdb".to_string())
        );
        assert!(
            summary.nodes[1]
                .changed_fields
                .as_ref()
                .unwrap()
                .contains(&"secret".to_string())
        );

        let content = verified
            .inspection_content(&summary.snapshot_id, 1)
            .unwrap();
        let parsed: serde_json::Value = serde_yaml::from_str(&content.yaml).unwrap();
        assert_eq!(parsed["mode"], "global");
        assert_eq!(parsed["mmdb"], "Country.mmdb");
        assert_eq!(parsed["secret"], "<redacted>");
        assert!(!content.yaml.contains("private"));
        assert!(!content.diff.as_ref().unwrap().hunks.is_empty());
        assert!(
            content
                .diff
                .as_ref()
                .unwrap()
                .hunks
                .iter()
                .flat_map(|hunk| &hunk.lines)
                .all(|line| !line.contains("private"))
        );

        let mut changed = effective;
        changed.revision.generation += 1;
        changed.revision.effective_hash = "effective-v8".into();
        assert!(
            snapshot
                .with_effective_config(changed.clone(), host, 3)
                .is_err()
        );
        snapshot.applied_binding.as_mut().unwrap().revision = changed.revision.clone();
        let newer = snapshot.with_effective_config(changed, host, 3).unwrap();
        assert_ne!(newer.inspection_id, verified.inspection_id);
        assert!(
            newer
                .inspection_content(&verified.inspection_id, 1)
                .is_err()
        );
        assert!(
            snapshot
                .inspection_content(&summary.snapshot_id, 1)
                .is_err()
        );
    }

    #[test]
    fn inspection_preserves_branch_links_and_change_baselines() {
        let value =
            |mode| Arc::new(ConfigValue::try_from(serde_json::json!({"mode": mode})).unwrap());
        let mut builder = ConfigSnapshotsBuilder::new_root(value("rule"), OperatorTag::BareRoot);
        builder
            .attach_independent_branch(
                builder.root_node_id(),
                ConfigSnapshotsBuilder::new_root(
                    value("direct"),
                    OperatorTag::FileConfigRoot {
                        profile_id: ProfileId("source".into()),
                        role: ConfigExecutionRole::CompositionContributor {
                            composition_id: ProfileId("combined".into()),
                            contributor_index: 0,
                        },
                    },
                ),
            )
            .unwrap();
        builder
            .push(
                OperatorTag::BuiltinStep {
                    selected_profile_id: None,
                    step: BuiltinStepKind::Finalizing,
                },
                value("global"),
            )
            .unwrap();

        let mut snapshot = snapshot();
        let (graph, final_node) = builder.build_stored_with_current().unwrap();
        snapshot.inspection = Arc::new(RuntimeInspectionData {
            graph,
            final_node,
            step_logs: Vec::new(),
        });
        let summary = snapshot.inspection_summary(None);
        let root = &summary.nodes[summary.root_id as usize];
        assert_eq!(summary.final_id, final_node);
        assert_eq!(
            summary.nodes[summary.final_id as usize].tag,
            OperatorTag::BuiltinStep {
                selected_profile_id: None,
                step: BuiltinStepKind::Finalizing,
            }
        );
        assert_eq!(root.next.len(), 2);
        for child in &root.next {
            let node = &summary.nodes[*child as usize];
            let content = snapshot
                .inspection_content(&summary.snapshot_id, *child)
                .unwrap();
            let config: serde_json::Value = serde_yaml::from_str(&content.yaml).unwrap();
            assert!(content.logs.is_empty());
            assert!(!node.has_logs);
            match &node.tag {
                OperatorTag::FileConfigRoot { .. } => {
                    assert_eq!(node.changed_fields, None);
                    assert_eq!(config["mode"], "direct");
                    assert!(content.diff.is_none());
                }
                OperatorTag::BuiltinStep { .. } => {
                    assert_eq!(node.changed_fields, Some(vec!["mode".to_string()]));
                    assert_eq!(config["mode"], "global");
                    let diff = content.diff.unwrap();
                    assert_eq!(diff.parent_id, summary.root_id);
                    assert_eq!(diff.hunks[0].lines, ["-mode: rule", "+mode: global"]);
                }
                _ => panic!("unexpected child"),
            }
        }
    }

    #[test]
    fn inspection_rejects_replaced_snapshot_and_missing_node() {
        let first = snapshot();
        let second = snapshot();
        assert!(second.inspection_content(&first.inspection_id, 0).is_err());
        assert!(
            first
                .inspection_content(&first.inspection_id, u32::MAX)
                .is_err()
        );
    }
}

impl super::ChimeraClient {
    fn inspection_reader(&self) -> RuntimeInspectionReader<'_> {
        RuntimeInspectionReader::new(
            self.core().as_ref(),
            self.core_api().as_ref(),
            self.reconciler().and_then(|owner| owner.snapshot_store()),
        )
    }

    /// The candidate kept for a failed change in this session.
    ///
    /// # Errors
    /// [`RuntimeError::RuntimeSnapshotChanged`] when this session no longer
    /// keeps it.
    pub async fn inspect_candidate_runtime(
        &self,
        id: &CandidateSnapshotId,
    ) -> Result<CandidateInspection, RuntimeError> {
        let key = id.to_string();
        self.candidates()
            .inspect(id, move |archive, stage| {
                Ok(CandidateInspection {
                    inspection: InspectionView::candidate(&key, archive).inspection_summary(),
                    halted: archive.halted.clone(),
                    stage,
                })
            })
            .await
    }

    /// One node of a kept candidate; only that node and its parent replay.
    ///
    /// # Errors
    /// The stale-snapshot or missing-node error when it is unavailable.
    pub async fn inspect_candidate_node(
        &self,
        id: &CandidateSnapshotId,
        node_id: u32,
    ) -> Result<RuntimeInspectionContent, RuntimeError> {
        let key = id.to_string();
        self.candidates()
            .inspect(id, move |archive, _| {
                InspectionView::candidate(&key, archive)
                    .inspection_content(&key, node_id)
                    .map_err(|error| {
                        error
                            .downcast::<RuntimeError>()
                            .unwrap_or(RuntimeError::RuntimeSnapshotChanged)
                    })
            })
            .await
    }

    pub async fn promoted_runtime(&self) -> Option<std::sync::Arc<RuntimeSnapshot>> {
        self.inspection_reader().promoted()
    }

    pub async fn runtime_config(&self) -> anyhow::Result<Option<serde_json::Value>> {
        self.promoted_runtime()
            .await
            .as_ref()
            .map(|state| state.config_json())
            .transpose()
    }

    pub async fn runtime_yaml(&self) -> anyhow::Result<String> {
        let state = self.promoted_runtime().await.ok_or_else(|| {
            anyhow::anyhow!(
                "runtime configuration is unavailable: no promoted runtime snapshot; \
                 start the selected core and apply a profile first"
            )
        })?;
        Ok(state.runtime_yaml().to_owned())
    }

    pub async fn inspect_runtime(&self) -> Option<RuntimeInspection> {
        self.inspection_reader().inspect_runtime().await
    }

    pub async fn inspect_applied_runtime(&self) -> Option<RuntimeInspection> {
        self.inspection_reader().inspect_applied_runtime().await
    }

    pub async fn inspect_runtime_node(
        &self,
        snapshot_id: &str,
        node_id: u32,
    ) -> anyhow::Result<RuntimeInspectionContent> {
        self.inspection_reader()
            .inspect_runtime_node(snapshot_id, node_id)
            .await
    }
}
