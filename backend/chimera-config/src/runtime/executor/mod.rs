//! Pure runtime pipeline executor: the "execution half" of the runtime
//! snapshot store (spec: docs/superpowers/specs/2026-07-04-runtime-pipeline-executor-design.md).

mod artifact;
mod builtin;
mod compose;
mod error;
mod include_all;
mod overlay;
mod plan;
mod ports;
mod scoped;
mod script_error;
mod value_util;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};

pub use crate::script_storage::ScriptExecutionContext;
pub use artifact::{
    HaltedStep, PartialArtifact, PipelineFailure, PipelineHalt, RuntimeArtifact, StepLog,
    StepLogEntry, StepLogLevel, TransformFailure,
};
pub use error::RuntimePipelineError;
use error::{SelectedProfileNotConfigSnafu, SelectedProfileNotFoundSnafu};
pub use ports::{PortError, ProfileContentSource, ScriptRunner};
pub use script_error::{ScriptExecutionError, ScriptOperation};

use crate::{
    clash::config::{
        overrides::{ClashGuardOverrides, TunOverrides},
        tun_stack::{TunCongestionController, TunStack},
    },
    profile::{
        ProfileDefinition, ProfileId, Profiles, ScriptRuntime, TransformDefinition, TransformKind,
    },
    runtime::{
        post_process::{apply_defaults, apply_settings, keep_inherited},
        snapshot::{
            BuiltinStepKind, ConfigExecutionRole, ConfigSnapshotsBuilder, OperatorTag,
            SnapshotNodeKey,
        },
        value::ConfigValue,
    },
};

pub struct RuntimePipelineInputs<'a> {
    /// Snapshot that already passed `Profiles::validate()` (spec §4.2).
    pub profiles: &'a Profiles,
    pub target: ExecutionTarget,
    pub guard: GuardInputs<'a>,
    /// `ClashConfig.enable_clash_fields`: gates both generic whitelist passes.
    pub whitelist_enabled: bool,
    /// Whether the selected core accepts Chimera Client's top-level `mmdb` extension.
    pub core_supports_mmdb: bool,
    pub tun: TunParams,
    /// Core-rendered DNS/Hosts tables; `None` keeps them profile-owned.
    pub dns: DnsParams,
    /// Match the reference: pre-expand `include-all*` groups when enabled.
    /// Disabled: pass the original keys through to the selected Core.
    pub expand_include_all: bool,
    /// Pre-gated and ordered by the caller against `ClashCore` (spec D3).
    pub builtin_transforms: &'a [BuiltinTransform],
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExecutionTarget {
    Selected(ProfileId),
    /// current = None: legacy bare-config path (spec §4.3).
    Bare,
}

pub struct GuardInputs<'a> {
    /// Serialized to kebab-case top-level keys and force-inserted (spec D6).
    pub overrides: &'a ClashGuardOverrides,
    /// Ports resolved by the caller — port probing IO never enters here.
    pub ports: ResolvedPortBindings,
    /// Required routing mark for Linux transparent capture.
    pub routing_mark: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResolvedPortBindings {
    pub mixed_port: u16,
    /// Legacy `port` (HTTP) key; absent when `None`.
    pub port: Option<u16>,
    pub socks_port: Option<u16>,
    pub redir_port: Option<u16>,
    pub tproxy_port: Option<u16>,
    /// `host:port`; absent when `None`.
    pub external_controller: Option<String>,
}

/// The DNS and Hosts tables this product controls for the selected core.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DnsParams {
    /// Written whole over the profile's `dns`; `None` leaves it to the profile.
    pub dns: Option<ConfigValue>,
    /// Written whole over the profile's `hosts`, removing it when empty.
    pub hosts: Option<ConfigValue>,
    /// Core-specific omissions and downgrades are visible in the build log.
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TunParams {
    pub enable: bool,
    pub overrides: TunOverrides,
    pub flavor: TunFlavor,
    /// Platform conditional as input: caller passes `cfg!(windows)` (spec §7.4).
    pub windows_fake_ip_filter: bool,
}

/// Caller derives from the core and its config features; executor stays
/// core-free.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TunFlavor {
    ClashRs,
    /// Chimera Client has its own TUN schema; Mihomo-only keys are omitted.
    ChimeraClient,
    Standard {
        stack: TunStackWrite,
        /// Forced while set; the caller sets it only for a written mips stack.
        /// Unset on a written mips stack, a profile's controller is removed so
        /// the core uses its own default.
        congestion_controller: Option<TunCongestionController>,
    },
}

/// The `tun.stack` writes from selected core capabilities, decided by the caller from what the core
/// reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TunStackWrite {
    /// The core does not read `stack`.
    Omitted,
    Selected(TunStack),
    /// The core does not support the selected stack, so `written` replaces it
    /// and the build logs a warning. The saved setting is left as it is.
    Downgraded {
        selected: TunStack,
        written: TunStack,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuiltinTransform {
    /// Display name recorded in the `BuiltinTransform` tag (e.g. "verge_hy_alpn").
    pub name: String,
    pub runtime: ScriptRuntime,
    pub source: String,
}

/// YAML text → `<<:` merge-key expansion → ConfigValue (spec D13; parity with
/// legacy `help::read_merge_mapping`, utils/help.rs:45-57).
pub(crate) fn parse_config_document(text: &str) -> Result<ConfigValue, String> {
    let mut value: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(text).map_err(|error| error.to_string())?;
    value.apply_merge().map_err(|error| error.to_string())?;
    ConfigValue::try_from(value).map_err(|error| format!("{error:?}"))
}

/// Accumulates step logs keyed by semantic node position (spec D8).
#[derive(Default)]
struct LogSink {
    entries: IndexMap<SnapshotNodeKey, Vec<StepLogEntry>>,
    failures: Vec<TransformFailure>,
}

impl LogSink {
    fn extend(&mut self, key: SnapshotNodeKey, entries: Vec<StepLogEntry>) {
        if entries.is_empty() {
            return;
        }
        self.entries.entry(key).or_default().extend(entries);
    }

    fn failed_profile(&mut self, id: &ProfileId, failed: bool) {
        if failed {
            self.failures
                .push(TransformFailure::Profile { id: id.to_string() });
        }
    }

    fn into_step_logs(self) -> Vec<StepLog> {
        self.entries
            .into_iter()
            .map(|(key, entries)| StepLog { key, entries })
            .collect()
    }
}

/// A pipeline stopped by `error`, holding the nodes recorded so far.
pub(super) struct Halted {
    pub error: RuntimePipelineError,
    pub builder: Option<Box<ConfigSnapshotsBuilder>>,
    /// The step that failed, when it is one a user can recognize.
    pub step: Option<HaltedStep>,
}

impl Halted {
    /// A stop at `step` before anything was recorded.
    fn at(error: RuntimePipelineError, step: HaltedStep) -> Self {
        Self {
            error,
            builder: None,
            step: Some(step),
        }
    }

    fn into_failure(self, logs: LogSink) -> PipelineFailure {
        // A graph that does not build has no prefix the viewer can trust.
        let partial = self
            .builder
            .and_then(|builder| (*builder).build_stored_with_current().ok())
            .map(|(graph, last_node)| {
                let keys: IndexSet<SnapshotNodeKey> =
                    graph.nodes.iter().map(|node| node.tag.node_key()).collect();
                let step_logs = logs
                    .into_step_logs()
                    .into_iter()
                    .filter(|log| keys.contains(&log.key))
                    .collect();
                Box::new(PartialArtifact {
                    graph,
                    last_node,
                    step_logs,
                    failed_step: self.step,
                })
            });
        PipelineFailure {
            error: self.error,
            partial,
        }
    }
}

impl From<RuntimePipelineError> for Halted {
    fn from(error: RuntimePipelineError) -> Self {
        Self {
            error,
            builder: None,
            step: None,
        }
    }
}

/// Unwraps `$result`, or stops the pipeline keeping the nodes `$builder`
/// recorded; `$step` names the step that failed.
macro_rules! or_halt {
    ($result:expr, $builder:expr) => {
        or_halt!(@stop $result, $builder, None)
    };
    ($result:expr, $builder:expr, $step:expr) => {
        or_halt!(@stop $result, $builder, Some($step))
    };
    (@stop $result:expr, $builder:expr, $step:expr) => {
        match $result {
            Ok(value) => value,
            Err(error) => {
                return Err(Halted {
                    error: error.into(),
                    builder: Some(Box::new($builder)),
                    step: $step,
                });
            }
        }
    };
}
pub(super) use or_halt;

/// Shared transform application (scoped / composition / global). Lenient by
/// design: every failure passes the config through and logs (spec D7). The
/// `TransformKind::Overlay` placeholder on defensive paths is display-only —
/// `node_key()` drops the kind.
pub(crate) fn apply_transform(
    profiles: &Profiles,
    content: &dyn ProfileContentSource,
    runner: &dyn ScriptRunner,
    transform_id: &ProfileId,
    target_profile_id: Option<&ProfileId>,
    current: &Arc<ConfigValue>,
) -> Result<(Arc<ConfigValue>, TransformKind, Vec<StepLogEntry>, bool), RuntimePipelineError> {
    let mut entries = Vec::new();

    let Some(item) = profiles.items.get(transform_id) else {
        entries.push(StepLogEntry::error(format!(
            "transform {transform_id} not found, passthrough"
        )));
        return Ok((current.clone(), TransformKind::Overlay, entries, true));
    };
    let ProfileDefinition::Transform { transform } = &item.definition else {
        entries.push(StepLogEntry::error(format!(
            "profile {transform_id} is not a transform, passthrough"
        )));
        return Ok((current.clone(), TransformKind::Overlay, entries, true));
    };

    let kind = transform.kind();
    let path = transform.source().materialized().file.clone();
    let text = match content.read(&path) {
        Ok(text) => text,
        Err(error) => {
            entries.push(StepLogEntry::error(format!(
                "read transform {transform_id} source at {path} failed, passthrough: {error}"
            )));
            return Ok((current.clone(), kind, entries, true));
        }
    };

    Ok(match transform {
        TransformDefinition::Overlay(_) => match parse_config_document(&text) {
            Ok(document) => {
                let (next, failed) =
                    overlay::apply_overlay(&document, (**current).clone(), runner, &mut entries)?;
                (Arc::new(next), kind, entries, failed)
            }
            Err(message) => {
                entries.push(StepLogEntry::error(format!(
                    "parse overlay {transform_id} failed, passthrough: {message}"
                )));
                (current.clone(), kind, entries, true)
            }
        },
        TransformDefinition::Script(script) => {
            let context = ScriptExecutionContext::transform_readonly(
                transform_id.clone(),
                target_profile_id.cloned(),
            )
            .with_options(script.options.clone());
            match runner.run_with_context(script.runtime, &text, current, &context, &mut entries) {
                Ok(next) => (Arc::new(next), kind, entries, false),
                Err(error) => {
                    let error = error::ordinary_script_error(error)?;
                    // Parity: enhance/utils.rs:118 — error log + passthrough.
                    entries.push(StepLogEntry::error(error.to_string()));
                    (current.clone(), kind, entries, true)
                }
            }
        }
    })
}

/// Executes the full pipeline for one target (spec §7.1 table + shared tail).
/// Rejects structural failures and missing engines; ordinary transform failures
/// remain lenient (spec D7).
///
/// # Errors
/// A stopped pipeline returns its error with the steps it completed, when it
/// had recorded any.
pub fn execute(
    inputs: &RuntimePipelineInputs<'_>,
    content: &dyn ProfileContentSource,
    runner: &dyn ScriptRunner,
) -> Result<RuntimeArtifact, PipelineFailure> {
    let mut logs = LogSink::default();
    run(inputs, content, runner, &mut logs).map_err(|halted| halted.into_failure(logs))
}

fn run(
    inputs: &RuntimePipelineInputs<'_>,
    content: &dyn ProfileContentSource,
    runner: &dyn ScriptRunner,
    logs: &mut LogSink,
) -> Result<RuntimeArtifact, Halted> {
    let (mut builder, mut working, selected) = match &inputs.target {
        ExecutionTarget::Bare => {
            let empty = Arc::new(value_util::empty_object());
            (
                ConfigSnapshotsBuilder::new_root(empty.clone(), OperatorTag::BareRoot),
                empty,
                None,
            )
        }
        ExecutionTarget::Selected(id) => {
            let Some(item) = inputs.profiles.items.get(id) else {
                return Err(SelectedProfileNotFoundSnafu {
                    profile: id.clone(),
                }
                .build()
                .into());
            };
            let ProfileDefinition::Config { config } = &item.definition else {
                return Err(SelectedProfileNotConfigSnafu {
                    profile: id.clone(),
                }
                .build()
                .into());
            };
            match config {
                crate::profile::ConfigDefinition::File(_) => {
                    let scoped = scoped::build_scoped_file(
                        inputs.profiles,
                        content,
                        runner,
                        logs,
                        id,
                        ConfigExecutionRole::Selected,
                    )?;
                    (scoped.builder, scoped.value, Some(id.clone()))
                }
                crate::profile::ConfigDefinition::Composition(composition) => {
                    let (builder, value) = compose::run_composition(
                        inputs.profiles,
                        content,
                        runner,
                        logs,
                        id,
                        composition,
                    )?;
                    (builder, value, Some(id.clone()))
                }
            }
        }
    };

    // Shared tail (spec §7.1): global → sample → field filter → keep
    // unmanaged → managed settings → defaults → builtin×N → include-all
    // expansion. Nyanpasu's own steps record the patch they made instead of
    // diffing the trees.
    for (index, transform_id) in inputs.profiles.global_transforms.iter().enumerate() {
        let (next, kind, entries, failed) = or_halt!(
            apply_transform(
                inputs.profiles,
                content,
                runner,
                transform_id,
                selected.as_ref(),
                &working,
            ),
            builder,
            HaltedStep::Transform {
                profile_id: transform_id.clone()
            }
        );
        let tag = OperatorTag::GlobalTransform {
            selected_profile_id: selected.clone(),
            transform_profile_id: transform_id.clone(),
            transform_kind: kind,
            step_index: index as u32,
        };
        logs.failed_profile(transform_id, failed);
        logs.extend(tag.node_key(), entries);
        or_halt!(builder.push(tag, next.clone()), builder);
        working = next;
    }

    // applied_fields sample (spec D9): current top-level keys, lowercased,
    // insertion order preserved.
    let mut applied_fields: IndexSet<String> = working
        .as_object_arc()
        .map(|map| map.keys().map(|key| key.to_ascii_lowercase()).collect())
        .unwrap_or_default();

    // Reference tail: field filter -> restore inherited values -> unified
    // managed settings -> defaults -> builtin scripts. One ownership plan
    // decides Guard, TUN, DNS and profile cache together.
    let step = |step| OperatorTag::BuiltinStep {
        selected_profile_id: selected.clone(),
        step,
    };
    let ownership = plan::ownership(&inputs.guard, &inputs.tun, &inputs.dns);
    if inputs.whitelist_enabled {
        let stage1 =
            builtin::stage1_fields_for_core(&inputs.profiles.valid, inputs.core_supports_mmdb);
        let (filtered, patch) = builtin::filter_fields(&working, &stage1);
        let filtered = Arc::new(filtered);
        or_halt!(
            builder.push_delta(
                step(BuiltinStepKind::WhitelistFieldFilter),
                filtered.clone(),
                patch,
            ),
            builder
        );
        let (next, patch) = keep_inherited(&filtered, &working, &ownership);
        working = Arc::new(next);
        or_halt!(
            builder.push_delta(step(BuiltinStepKind::KeepUnmanaged), working.clone(), patch),
            builder
        );
    }

    let managed_settings = step(BuiltinStepKind::ManagedSettings);
    logs.extend(
        managed_settings.node_key(),
        plan::managed_settings_logs(&inputs.tun, &inputs.dns, &working),
    );
    let (next, patch) = apply_settings(&working, &ownership);
    working = Arc::new(next);
    or_halt!(
        builder.push_delta(managed_settings, working.clone(), patch),
        builder
    );

    let (next, patch) = apply_defaults(&working, &ownership);
    working = Arc::new(next);
    or_halt!(
        builder.push_delta(step(BuiltinStepKind::Defaults), working.clone(), patch),
        builder
    );

    for (index, builtin_transform) in inputs.builtin_transforms.iter().enumerate() {
        let mut entries = Vec::new();
        let result = runner.run_with_context(
            builtin_transform.runtime,
            &builtin_transform.source,
            &working,
            &ScriptExecutionContext::builtin(selected.clone()),
            &mut entries,
        );
        let tag = OperatorTag::BuiltinTransform {
            selected_profile_id: selected.clone(),
            name: builtin_transform.name.clone(),
            step_index: index as u32,
        };
        let next = match result {
            Ok(value) => Arc::new(value),
            Err(error) => {
                let error = or_halt!(
                    error::ordinary_script_error(error),
                    builder,
                    HaltedStep::BuiltinTransform {
                        name: builtin_transform.name.clone()
                    }
                );
                // Parity: builtin errors are swallowed with a log (mod.rs:136-141),
                // now retained instead of discarded (spec §13 #7).
                entries.push(StepLogEntry::error(error.to_string()));
                logs.failures.push(TransformFailure::Builtin {
                    name: builtin_transform.name.clone(),
                });
                working.clone()
            }
        };
        logs.extend(tag.node_key(), entries);
        or_halt!(builder.push(tag, next.clone()), builder);
        working = next;
    }

    working = Arc::new(builtin::final_field_filter(
        &working,
        inputs.whitelist_enabled,
        inputs.core_supports_mmdb,
    ));
    or_halt!(
        builder.push(step(BuiltinStepKind::FinalFieldFilter), working.clone()),
        builder
    );

    if inputs.expand_include_all {
        let (next, entries) = include_all::expand_include_all(&working);
        let tag = step(BuiltinStepKind::IncludeAllExpansion);
        logs.extend(tag.node_key(), entries);
        working = Arc::new(next);
        or_halt!(builder.push(tag, working.clone()), builder);
    }

    working = Arc::new(builtin::finalize_post_defaults(&working));
    or_halt!(
        builder.push(step(BuiltinStepKind::Finalizing), working.clone()),
        builder
    );

    // Legacy mod.rs:155-157 parity: intersect with the selected core's
    // supported field set; IndexSet preserves insertion order.
    applied_fields.retain(|key| {
        builtin::known_fields_for_core(inputs.core_supports_mmdb).any(|field| field == key)
    });

    let (graph, final_node) = builder
        .build_stored_with_current()
        .map_err(RuntimePipelineError::from)?;
    let transform_failures = logs.failures.clone();
    let logs = std::mem::take(logs);
    Ok(RuntimeArtifact {
        final_config: working,
        graph,
        final_node,
        step_logs: logs.into_step_logs(),
        applied_fields,
        transform_failures,
    })
}
