//! The shared RuntimeReconciler actor. One mailbox, one workflow owner.
use super::{
    actor_state::{MailboxWorkflow, RuntimeReconcilerMailbox},
    client::Message,
    completion::{
        HandoffContinuation, RebuildAction, checked_clash_notice, rebuild_after_completion,
    },
    dispatch::RequestAdmission,
    mailbox::{CoreLifecycleStatus, DirtyTick, Mailbox, MailboxTimers},
    plan::{RunIntent, Trigger},
    status::ReconcilerStatus,
    worker::WorkerCompletion,
    workflow::RuntimeReconcilerState,
};
#[cfg(any(test, feature = "test-support"))]
use super::{
    dispatch::{apply_pending_startup_retry_lease_failures, record_startup_retry_lease_failure},
    worker::{spawn_service_recovery_lease, spawn_startup_retry_lease},
};
#[cfg(any(test, feature = "test-support"))]
use crate::actor_v2::service_status::ServiceHostWatch;
use crate::client::core_lifecycle::{
    RECOVERY_INTERVAL, command::Command, ports::ServiceLifecyclePort,
};
use ractor::{Actor, ActorProcessingErr, ActorRef};
#[cfg(any(test, feature = "test-support"))]
use std::collections::VecDeque;
use std::{
    marker::PhantomData,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

pub struct RuntimeReconcilerActor<W, P>(PhantomData<fn() -> (W, P)>);
impl<W, P> RuntimeReconcilerActor<W, P> {
    pub fn new() -> Self {
        Self(PhantomData)
    }
}
impl<W, P> Default for RuntimeReconcilerActor<W, P> {
    fn default() -> Self {
        Self::new()
    }
}

pub struct RuntimeReconcilerArgs<W> {
    pub application: crate::client::application::ApplicationClient,
    pub schedule_ticks: bool,
    pub closing_token: tokio_util::sync::CancellationToken,
    pub(in crate::client) intent_store: Arc<dyn super::ports::CoreRunIntentStore>,
    pub reconciler: tokio::sync::watch::Sender<ReconcilerStatus>,
    pub workflow: W,
    pub host: super::actor_state::HostHooks,
    pub status: tokio::sync::watch::Sender<CoreLifecycleStatus>,
    #[cfg(any(test, feature = "test-support"))]
    pub service_status: Option<ServiceHostWatch>,
    pub service: Arc<dyn ServiceLifecyclePort>,
    pub source_authority:
        Option<Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>>,
    pub ownership: crate::client::core_lifecycle::SharedOwnership,
    pub startup_recovery_pending: Arc<AtomicBool>,
}

// The Windows desktop regression needs to distinguish a slow Core operation
// from a synchronous Actor mailbox handler blocking a Checked ACK. This probe
// is compiled only into the isolated E2E executable; it never changes admission.
#[cfg(feature = "e2e")]
struct E2eCoreMailboxProbe {
    kind: &'static str,
    started: std::time::Instant,
}

#[cfg(feature = "e2e")]
impl E2eCoreMailboxProbe {
    fn begin(kind: &'static str) -> Self {
        if matches!(
            kind,
            "checked" | "completed" | "service_readiness" | "service_recovery_tick"
        ) {
            tracing::warn!(target: "chimera::e2e_core_mailbox", kind, stage = "entered", "CoreLifecycle mailbox stage");
        }
        Self {
            kind,
            started: std::time::Instant::now(),
        }
    }
}

#[cfg(feature = "e2e")]
impl Drop for E2eCoreMailboxProbe {
    fn drop(&mut self) {
        let elapsed_ms = self.started.elapsed().as_millis();
        if elapsed_ms >= 100 || matches!(self.kind, "checked" | "completed") {
            tracing::warn!(target: "chimera::e2e_core_mailbox", kind = self.kind, stage = "finished", elapsed_ms = elapsed_ms as u64, "CoreLifecycle mailbox stage");
        }
    }
}

impl<W: MailboxWorkflow<P>, P: Send + 'static> Actor for RuntimeReconcilerActor<W, P> {
    type Msg = Message<W, P>;
    type State = RuntimeReconcilerMailbox<W, P>;
    type Arguments = RuntimeReconcilerArgs<W>;

    async fn pre_start(
        &self,
        myself: ActorRef<Self::Msg>,
        args: Self::Arguments,
    ) -> Result<Self::State, ActorProcessingErr> {
        let initial_app = args
            .workflow
            .lifecycle()
            .as_ref()
            .application
            .snapshot()
            .state;
        let initial_run = match initial_app.core_run_intent {
            chimera_config::application::CoreRunIntent::Running => RunIntent::Running,
            chimera_config::application::CoreRunIntent::Stopped => RunIntent::Stopped,
        };
        let mut runtime = RuntimeReconcilerState {
            application: Some(args.application),
            schedule_ticks: args.schedule_ticks,
            closing_token: args.closing_token,
            run_intent: initial_run,
            ..RuntimeReconcilerState::default()
        };
        runtime
            .service_release_debt
            .observe_preference(initial_app.enable_service_mode);
        Ok(RuntimeReconcilerMailbox {
            intent_store: args.intent_store,
            mailbox: Mailbox::new(args.status, args.ownership),
            timers: MailboxTimers::new(&myself, RECOVERY_INTERVAL, || Message::ServiceRecoveryTick),
            reconciler: args.reconciler,
            startup_report: None,
            workflow: Some(args.workflow),
            host: args.host,
            pending_mutation_connection: None,
            #[cfg(any(test, feature = "test-support"))]
            pending_startup_retry_lease_failures: VecDeque::new(),
            #[cfg(any(test, feature = "test-support"))]
            startup_retry_lease_failure_observer: None,
            #[cfg(any(test, feature = "test-support"))]
            service_status: args.service_status,
            service: args.service,
            runtime,
            source_authority: args.source_authority,
            service_recovery_inflight: false,
            startup_recovery_pending: args.startup_recovery_pending,
        })
    }

    async fn handle(
        &self,
        myself: ActorRef<Self::Msg>,
        message: Self::Msg,
        state: &mut Self::State,
    ) -> Result<(), ActorProcessingErr> {
        #[cfg(feature = "e2e")]
        let _mailbox_probe = E2eCoreMailboxProbe::begin(match &message {
            Message::Checked { .. } => "checked",
            Message::Completed { .. } => "completed",
            #[cfg(feature = "test-support")]
            Message::ObserveService { .. } => "observe_service",
            Message::ServiceReadiness => "service_readiness",
            #[cfg(feature = "test-support")]
            Message::ServiceProbeFailed => "service_probe_failed",
            Message::ServiceRecoveryTick => "service_recovery_tick",
            Message::Request(_) => "request",
            _ => "other",
        });
        state.runtime.sync_health_check(state.service.as_ref());
        match message {
            Message::AbortChecked { domain, request } => {
                let count = state
                    .runtime
                    .abort_checked_candidate(domain, request.as_deref());
                tracing::debug!(
                    ?domain,
                    ?request,
                    count,
                    "discarded uncommitted checked candidates"
                );
            }
            Message::InstallCandidateGate { gate, reply } => {
                let result = if state.runtime.closing() || state.mailbox.shutting_down {
                    Err(anyhow::anyhow!("core lifecycle is shutting down"))
                } else {
                    state
                        .workflow
                        .as_ref()
                        .ok_or_else(|| anyhow::anyhow!("core lifecycle workflow is busy"))
                        .and_then(|workflow| {
                            workflow.lifecycle().as_ref().install_checked_gate(gate)
                        })
                };
                let _ = reply.send(result);
            }
            Message::Checked { checked, reply } => {
                // Both admission paths reject a closed or uncertain mailbox.
                // Only direct submissions retain checked bytes. A recoverable
                // startup owner re-plans from its new committed target.
                let mut facts = state.source_dispatch_facts();
                if checked.is_none()
                    && !facts.startup_owner_unproven
                    && state
                        .workflow
                        .as_ref()
                        .is_some_and(|workflow| workflow.progress().has_unresolved_attempt())
                {
                    facts.uncertain = true;
                }
                let result = state.runtime.admit_checked_candidate(checked, facts);
                let _ = reply.send(result);
            }
            Message::Request(request) => {
                if matches!(&request.command, Command::ServiceEndpointDown(..)) {
                    state.service_recovery_inflight = true;
                }
                #[cfg(any(test, feature = "test-support"))]
                let service_connected =
                    matches!(&request.command, Command::PatchApplicationConfig { .. })
                        && state
                            .service
                            .actor_status()
                            .is_some_and(|status| status.is_ready());
                match state.runtime.request(
                    &mut state.mailbox,
                    request,
                    #[cfg(any(test, feature = "test-support"))]
                    service_connected,
                ) {
                    RequestAdmission::Accepted => {}
                    RequestAdmission::Close => state.close(),
                    RequestAdmission::Reject(request, reason) => {
                        state.reject(request, anyhow::anyhow!(reason.message()));
                    }
                }
            }

            Message::Completed { completion } => {
                let WorkerCompletion {
                    intent_round,
                    id,
                    workflow,
                    terminal,
                    result,
                    workflow_panicked,
                    lower_outcome_uncertain,
                    #[cfg(any(test, feature = "test-support"))]
                    service_restart_policy,
                    #[cfg(any(test, feature = "test-support"))]
                    service_probe,
                    retry_reconcile_on_failure,
                    recover,
                    service_endpoint_recovery,
                    shutdown,
                    request_runtime_rebuild,
                    deferred_retry,
                    reconciled,
                } = completion;
                if state
                    .mailbox
                    .active
                    .as_ref()
                    .is_some_and(|active| active.response.id == id)
                {
                    let lifecycle = workflow.lifecycle();
                    // As in ref, an installed binary may owe a restart for this
                    // session. Only an explicit Start changes the stored choice.
                    if let Some(active) = state.mailbox.active.as_mut()
                        && matches!(active.trigger, Trigger::BinaryReplaced { .. })
                        && lifecycle.as_ref().progress.lock().binary_restart
                    {
                        state.runtime.run_intent = RunIntent::Running;
                        active.trigger = Trigger::BinaryReplaced { restart: true };
                    }
                    let super::completion::CompletedRound {
                        active,
                        result,
                        source_advanced,
                        round,
                        runtime_binding,
                    } = super::completion::observe_completed(
                        &mut state.mailbox,
                        &state.runtime,
                        lifecycle.as_ref(),
                        id,
                        result,
                        workflow_panicked,
                        lower_outcome_uncertain,
                        reconciled,
                        #[cfg(any(test, feature = "test-support"))]
                        service_probe.is_some(),
                        #[cfg(not(any(test, feature = "test-support")))]
                        false,
                        shutdown,
                        intent_round,
                        terminal,
                        || workflow.lifecycle().as_ref().effect_port_binding(),
                    )
                    .await
                    .expect("matched active lifecycle operation");
                    let verified_running = round.verified_running;
                    state.runtime.service_release_debt.observe_preference(
                        lifecycle
                            .as_ref()
                            .application
                            .snapshot()
                            .state
                            .enable_service_mode,
                    );
                    state.runtime.observe_round_connection(&round);
                    // Legacy SetConfig UI messages describe the outcome of
                    // Core refresh, not source persistence. Checked Clash
                    // follows the same semantics once the Actor settles it.
                    if let Some(notice) =
                        checked_clash_notice(active.checked_clash, &result, verified_running)
                    {
                        (state.host.checked_clash_notice)(notice);
                    }
                    // This belongs to the existing LocalRuntimeHost. The
                    // status projection only records outstanding publication
                    // debt and cannot mutate or duplicate the runtime product.
                    let lifecycle = workflow.lifecycle().as_ref();
                    let context = lifecycle.candidates.clone();
                    let (pending_product, candidate) = match context.as_ref() {
                        Some(context) => context.pending_publication().await,
                        None => (lifecycle.pending_runtime_product_target(), None),
                    };
                    state.reconciler.send_modify(|status| {
                        status.observe_publication_candidate(pending_product.as_deref(), candidate)
                    });
                    state.publish_maintenance();
                    state
                        .startup_report
                        .clone_from(&workflow.progress().startup_report);
                    state.workflow = Some(workflow);
                    if service_endpoint_recovery {
                        state.service_recovery_inflight = false;
                    }
                    if state.runtime.observe_host_completion(
                        active.trigger,
                        service_endpoint_recovery,
                        &result,
                    ) {
                        state.publish_maintenance();
                    }
                    W::restore_pending_connection(state);
                    if let Some(ports) = runtime_binding
                        && let Some(application_workflow) = state.workflow.as_ref()
                    {
                        application_workflow.runtime_bound(ports);
                    }
                    #[cfg(any(test, feature = "test-support"))]
                    apply_pending_startup_retry_lease_failures(
                        state.workflow.as_mut().map(W::progress_mut),
                        &mut state.pending_startup_retry_lease_failures,
                    );
                    if let Some((identity, next_attempt)) = state
                        .workflow
                        .as_ref()
                        .and_then(|workflow| workflow.progress().startup_retry_schedule())
                    {
                        state.schedule_startup_retry(&myself, identity, next_attempt);
                    }
                    state.mailbox.uncertain |= workflow_panicked || lower_outcome_uncertain;

                    #[cfg(any(test, feature = "test-support"))]
                    match service_probe {
                        Some(Ok(info)) => {
                            state.publish_service_status_with_policy(info, service_restart_policy)
                        }
                        Some(Err(error)) => {
                            tracing::debug!(%error, "failed to refresh service status after mutation");
                            state.publish_service_probe_failure();
                        }
                        None => {}
                    }

                    let (failed, retry) = super::completion::settle_completed(
                        &mut state.mailbox,
                        &mut state.runtime,
                        &state
                            .workflow
                            .as_ref()
                            .expect("completed workflow was restored")
                            .lifecycle()
                            .as_ref()
                            .progress,
                        &state.reconciler,
                        round,
                        active.response,
                        active.handoff,
                        active.trigger,
                        &active.observed_sources,
                        reconciled,
                        shutdown,
                        result,
                    );
                    if let Some(context) = context {
                        let conclusion = state.reconciler.borrow().conclusion.clone();
                        let attempt = state
                            .workflow
                            .as_ref()
                            .expect("completed workflow was restored")
                            .lifecycle()
                            .as_ref()
                            .progress
                            .lock()
                            .attempt();
                        context.hold_reportable(&conclusion, attempt).await;
                    }
                    if let Some((digest, next_attempt)) = super::completion::settle_deferred_retry(
                        state.workflow.as_mut().map(W::progress_mut),
                        deferred_retry,
                        reconciled,
                        failed,
                        state.mailbox.uncertain,
                        retry,
                    )
                    .await
                    {
                        state.schedule_deferred_retry(&myself, digest, next_attempt);
                    }

                    #[cfg(feature = "e2e")]
                    tracing::warn!(target: "chimera::e2e_core_mailbox", stage = "completed_retry_settled", "CoreLifecycle completion stage");
                    match state.runtime.retry_completed_source(
                        retry_reconcile_on_failure,
                        failed,
                        source_advanced,
                        state.mailbox.uncertain,
                        state.mailbox.shutting_down,
                        state.mailbox.owner_unproven(),
                    ) {
                        RebuildAction::None => {}
                        RebuildAction::RecoverStartup => state.request_startup_recovery(&myself),
                        RebuildAction::ScheduleRuntime => state.mark_runtime_dirty(&myself),
                    }
                    match rebuild_after_completion(
                        request_runtime_rebuild,
                        state.mailbox.shutting_down,
                        state.mailbox.owner_unproven(),
                        state.mailbox.uncertain,
                    ) {
                        RebuildAction::None => {}
                        RebuildAction::RecoverStartup => state.request_startup_recovery(&myself),
                        RebuildAction::ScheduleRuntime => {
                            let deferred = state
                                .workflow
                                .as_ref()
                                .and_then(|workflow| workflow.progress().deferred_retry());
                            if let Some((digest, next_attempt)) = deferred {
                                state.schedule_deferred_retry(&myself, digest, next_attempt);
                            } else {
                                state.mark_runtime_dirty(&myself);
                            }
                        }
                    }
                    if !state.runtime.closing()
                        && recover
                        && failed
                        && !state.mailbox.uncertain
                        && !state.mailbox.shutting_down
                    {
                        tracing::error!("failed to recover core; scheduling retry");
                        state
                            .timers
                            .after(&myself, Duration::from_secs(5), || Message::RecoverCore);
                    }
                    state.follow_service().await;
                    state.rearm_deferred_dirty_after_owner(&myself);
                    match state.runtime.complete_handoff(
                        active.trigger,
                        reconciled,
                        failed,
                        verified_running,
                        state.mailbox.uncertain,
                        state.mailbox.owner_unproven(),
                        state.mailbox.shutting_down,
                    ) {
                        HandoffContinuation::None => {}
                        HandoffContinuation::ClearMaintenance => state.publish_maintenance(),
                        HandoffContinuation::MarkDirty => state.mark_runtime_dirty(&myself),
                    }
                    state
                        .schedule_service_release(active.trigger == Trigger::Retry)
                        .await;
                } else {
                    tracing::warn!(%id, "ignoring stale core lifecycle completion");
                }
            }
            Message::ReadStartupReport { reply } => {
                let report = state.startup_report.as_deref().cloned();
                let _ = reply.send(report);
            }
            #[cfg(feature = "test-support")]
            Message::ObserveService { info } => {
                state.publish_service_status(info);
                state.follow_service().await;
                state.replan_retained_source_on_service_change(&myself);
                state.rearm_deferred_dirty_after_owner(&myself);
                state.schedule_service_release(false).await;
            }
            Message::ServiceReadiness => {
                state.follow_service().await;
                state.replan_retained_source_on_service_change(&myself);
                state.rearm_deferred_dirty_after_owner(&myself);
                state.schedule_service_release(false).await;
            }
            #[cfg(feature = "test-support")]
            Message::ServiceProbeFailed => {
                state.publish_service_probe_failure();
                state.follow_service().await;
                state.schedule_service_release(false).await;
            }
            Message::ServiceRecoveryTick => {
                let can_recover = !state.runtime.closing()
                    && !state.mailbox.uncertain
                    && !state.mailbox.shutting_down
                    && state.mailbox.idle()
                    && !state.service_recovery_inflight;
                if can_recover
                    && state.workflow.as_ref().is_some_and(|workflow| {
                        !workflow.progress().has_unresolved_attempt()
                            && workflow.lifecycle().as_ref().recovery_due()
                    })
                {
                    state.service_recovery_inflight = true;
                    state.runtime.service_recovery_maintenance =
                        Some("Service endpoint recovery is in progress".into());
                    state.publish_maintenance();
                    #[cfg(not(any(test, feature = "test-support")))]
                    state.push_background(Command::ServiceEndpointDown());
                    #[cfg(any(test, feature = "test-support"))]
                    if state.service.service_client().is_some() {
                        state.push_background(Command::ServiceEndpointDown(None));
                    } else {
                        let service = state.service.clone();
                        let actor = myself.clone();
                        let operation_id = chimera_core_manager::OperationId::generate();
                        spawn_service_recovery_lease(
                            actor,
                            service,
                            operation_id,
                            Message::Request,
                            || Message::ServiceRecoveryLeaseFailed,
                        );
                    }
                }
            }
            #[cfg(any(test, feature = "test-support"))]
            Message::ServiceRecoveryLeaseFailed => {
                state.service_recovery_inflight = false;
                state.runtime.service_recovery_maintenance =
                    Some("Service endpoint recovery is waiting for a transition lease".into());
                state.publish_maintenance();
            }
            Message::RecoverCore => {
                if state.mailbox.uncertain || state.mailbox.shutting_down {
                    tracing::warn!(
                        uncertain = state.mailbox.uncertain,
                        shutting_down = state.mailbox.shutting_down,
                        "ignoring crash recovery because lifecycle is unavailable"
                    );
                } else {
                    tracing::info!("queueing core recovery through lifecycle actor");
                    state.push_background(Command::RecoverCore);
                }
            }
            Message::SourceCommitted {
                domain,
                version,
                reconcile_requested,
                startup_recovery_required,
            } => {
                let mut facts = state.source_dispatch_facts();
                facts.queued_checked =
                    state
                        .mailbox
                        .pending
                        .iter()
                        .rev()
                        .find_map(|request| match &request.command {
                            Command::ApplyChecked {
                                domain: pending,
                                version,
                                interrupt_mode,
                                ..
                            } if *pending == domain && request.response.reply.is_none() => {
                                Some((*version, *interrupt_mode))
                            }
                            _ => None,
                        });
                let dispatch = state.runtime.dispatch_source_committed(
                    domain,
                    version,
                    reconcile_requested,
                    startup_recovery_required,
                    facts,
                );
                state.apply_source_dispatch(&myself, domain, version, dispatch);
            }
            Message::CheckedSourceCommitted {
                domain,
                version,
                request,
            } => {
                let facts = state.source_dispatch_facts();
                let dispatch = state.runtime.dispatch_checked_source(
                    domain,
                    version,
                    request.as_deref(),
                    facts,
                );
                state.apply_source_dispatch(&myself, domain, version, dispatch);
            }
            Message::ApplyCheckedCommitted {
                domain,
                version,
                target,
                authority,
                reply,
            } => {
                let facts = state.source_dispatch_facts();
                if let Some(checked) = state
                    .runtime
                    .take_explicit_checked(domain, version, &target, facts)
                {
                    state.mailbox.enqueue_checked_source(
                        checked,
                        domain,
                        version,
                        authority,
                        Some(reply),
                    );
                } else {
                    let _ = reply.send(Err(anyhow::anyhow!(
                        "checked candidate has no matching committed source or Core owner"
                    )));
                }
            }
            Message::RuntimeDirty => {
                if state.runtime.run_intent == RunIntent::Stopped
                    || state.mailbox.uncertain
                    || state.mailbox.shutting_down
                {
                    tracing::debug!(
                        ?state.runtime.run_intent,
                        uncertain = state.mailbox.uncertain,
                        shutting_down = state.mailbox.shutting_down,
                        "ignoring runtime dirty signal while stopped or unavailable"
                    );
                } else if state.mailbox.owner_unproven() {
                    state.request_startup_recovery(&myself);
                } else {
                    state.mark_runtime_dirty(&myself);
                }
            }
            Message::DirtyTick => {
                let owner_transition = state.owner_transition_pending();
                match state.runtime.dirty_tick(
                    state.mailbox.uncertain,
                    state.mailbox.shutting_down,
                    owner_transition,
                    state.mailbox.queue_full(),
                ) {
                    DirtyTick::None => {}
                    DirtyTick::Reconcile => state.push_background(Command::Reconcile),
                    DirtyTick::SourceCommitted => state.push_background(Command::ReconcileSource),
                }
            }
            Message::StartupRecoveryFinished { succeeded } => {
                if succeeded {
                    state.replan_retained_source_on_service_change(&myself);
                    state.rearm_deferred_dirty_after_owner(&myself);
                }
            }
            Message::StartupRetryDue { identity } => {
                use super::dispatch::{StartupRetryAdmission, admit_startup_retry};
                match admit_startup_retry(
                    &state.mailbox,
                    &state.runtime,
                    state.workflow.as_mut().map(W::progress_mut),
                    &identity,
                ) {
                    StartupRetryAdmission::Ignore => {}
                    StartupRetryAdmission::Reschedule(deadline) => {
                        state.schedule_startup_retry(&myself, identity, deadline)
                    }
                    #[cfg(any(test, feature = "test-support"))]
                    StartupRetryAdmission::Ready if state.service.service_client().is_none() => {
                        let service = state.service.clone();
                        let actor = myself.clone();
                        let operation_id = chimera_core_manager::OperationId::generate();
                        let observer = state.startup_retry_lease_failure_observer.take();
                        spawn_startup_retry_lease(
                            actor,
                            service,
                            operation_id,
                            identity,
                            Message::Request,
                            move |identity, reason| Message::StartupRetryLeaseFailed {
                                identity,
                                reason,
                                observer,
                            },
                        );
                    }
                    StartupRetryAdmission::Ready => {
                        let operation_id = chimera_core_manager::OperationId::generate();
                        state.mailbox.pending.push_back(super::mailbox::Request {
                            command: Command::RetryStartup {
                                operation_id,
                                identity,
                                #[cfg(any(test, feature = "test-support"))]
                                transition: None,
                            },
                            response: super::mailbox::Response {
                                id: operation_id,
                                reply: None,
                            },
                            deferred_retry: None,
                        });
                    }
                }
            }
            #[cfg(any(test, feature = "test-support"))]
            Message::StartupRetryLeaseFailed {
                identity,
                reason,
                observer,
            } => {
                record_startup_retry_lease_failure(
                    state.workflow.as_mut().map(W::progress_mut),
                    &mut state.pending_startup_retry_lease_failures,
                    identity,
                    reason,
                );
                if let Some((identity, next_attempt)) = state
                    .workflow
                    .as_ref()
                    .and_then(|workflow| workflow.progress().startup_retry_schedule())
                {
                    state.schedule_startup_retry(&myself, identity, next_attempt);
                }
                if let Some(observer) = observer {
                    let _ = observer.send(());
                }
            }
            Message::DeferredRetry { digest } => {
                let core = state
                    .workflow
                    .as_ref()
                    .map(|workflow| workflow.lifecycle().as_ref().core.clone());
                let workflow = state
                    .workflow
                    .as_mut()
                    .zip(core.as_deref())
                    .map(|(workflow, core)| (workflow.progress_mut(), core));
                if let Some(next_attempt) =
                    super::dispatch::dispatch_deferred_retry(&mut state.mailbox, workflow, &digest)
                        .await
                {
                    state.schedule_deferred_retry(&myself, digest, next_attempt);
                }
            }
            #[allow(unreachable_patterns)]
            other => {
                if !W::handle_test_message(other, state).await? {
                    return Ok(());
                }
            }
        }
        state.drive(&myself);
        Ok(())
    }

    async fn post_stop(
        &self,
        _myself: ActorRef<Self::Msg>,
        state: &mut Self::State,
    ) -> Result<(), ActorProcessingErr> {
        state.timers.cancel();
        // The workflow (and its transaction) is moved into the
        // active task. An unexpected Actor stop cannot drop that owner while
        // it might still be mutating Core or committing a profile decision.
        // The outcome is unproven because its Completed message was not
        // handled; do not publish a successful runtime conclusion.
        state.runtime.closing_token.cancel();
        state.runtime.sync_health_check(state.service.as_ref());
        state.mailbox.join_lost_worker().await;
        state.runtime.checked.clear();
        state.reconciler.send_modify(ReconcilerStatus::close);
        Ok(())
    }
}
