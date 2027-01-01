//! Lower-host operation admission and terminal evidence. Dropping a caller
//! does not cancel the admitted operation or its recoverable result.
use chimera_core_manager::CoreError;
use std::{
    collections::{HashMap, VecDeque},
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

const LOCAL_OPERATION_WAIT: Duration = Duration::from_secs(60);
const LOCAL_OPERATION_HISTORY: usize = 64;

struct MutationReplyGuard {
    outcome_uncertain: Arc<AtomicBool>,
    armed: bool,
}

impl MutationReplyGuard {
    fn new(outcome_uncertain: Arc<AtomicBool>) -> Self {
        Self {
            outcome_uncertain,
            armed: true,
        }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for MutationReplyGuard {
    fn drop(&mut self) {
        if self.armed {
            self.outcome_uncertain.store(true, Ordering::Release);
        }
    }
}

type LocalOperationId = u64;

#[derive(Debug, Clone)]
pub enum MutationResult {
    Running,
    Completed(Result<(), MutationFailure>),
    Uncertain(String),
}

#[derive(Debug, Clone)]
pub enum MutationFailure {
    ProfileCheck(crate::client::reconciler::workflow_mutation::RuntimeCheckFailure),
    Core(CoreError),
    Other(String),
}

pub fn mutation_failure_error(failure: MutationFailure) -> anyhow::Error {
    match failure {
        MutationFailure::ProfileCheck(error) => anyhow::Error::new(error),
        MutationFailure::Core(error) => anyhow::Error::new(error),
        MutationFailure::Other(error) => anyhow::anyhow!(error),
    }
}

impl MutationResult {
    fn is_terminal(&self) -> bool {
        !matches!(self, Self::Running)
    }
}

#[derive(Debug, Default)]
struct LocalOperationRegistryState {
    records: HashMap<LocalOperationId, tokio::sync::watch::Receiver<MutationResult>>,
    order: VecDeque<LocalOperationId>,
}

#[derive(Debug)]
pub struct LocalOperationRegistry {
    next_id: AtomicU64,
    state: parking_lot::Mutex<LocalOperationRegistryState>,
}

impl LocalOperationRegistry {
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            state: parking_lot::Mutex::new(LocalOperationRegistryState::default()),
        }
    }

    pub fn submit<F>(&self, operation: &'static str, future: F) -> LocalOperationId
    where
        F: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = tokio::sync::watch::channel(MutationResult::Running);
        {
            let mut state = self.state.lock();
            state.records.insert(id, rx);
            state.order.push_back(id);
            while state.records.len() > LOCAL_OPERATION_HISTORY {
                let Some(position) = state.order.iter().position(|candidate| {
                    state
                        .records
                        .get(candidate)
                        .is_some_and(|receiver| receiver.borrow().is_terminal())
                }) else {
                    break;
                };
                if let Some(evicted) = state.order.remove(position) {
                    state.records.remove(&evicted);
                }
            }
        }
        tokio::spawn(async move {
            // Lower-host mutations are already recoverable at this boundary;
            // ensure only the current poll is treated as recoverable.
            let result = match chimera_panics::catch_recoverable_future(future).await {
                Ok(result) => MutationResult::Completed(result.map_err(|error| {
                    match error.downcast::<
                        crate::client::reconciler::workflow_mutation::RuntimeCheckFailure,
                    >() {
                        Ok(error) => MutationFailure::ProfileCheck(error),
                        Err(error) => match error.downcast::<CoreError>() {
                            Ok(error) => MutationFailure::Core(error),
                            Err(error) => MutationFailure::Other(error.to_string()),
                        },
                    }
                })),
                Err(_) => {
                    MutationResult::Uncertain(format!("{operation} panicked after admission"))
                }
            };
            let _ = tx.send(result);
        });
        id
    }

    pub async fn wait(&self, id: LocalOperationId, timeout: Duration) -> Option<MutationResult> {
        let mut receiver = self.state.lock().records.get(&id)?.clone();
        let wait = async move {
            loop {
                let current = receiver.borrow().clone();
                if current.is_terminal() {
                    return current;
                }
                if receiver.changed().await.is_err() {
                    return receiver.borrow().clone();
                }
            }
        };
        tokio::time::timeout(timeout, wait).await.ok()
    }
}

pub async fn run_in_place_mutation<T, F>(
    outcome_uncertain: Arc<AtomicBool>,
    operation: &'static str,
    future: F,
) -> anyhow::Result<T>
where
    F: Future<Output = anyhow::Result<T>>,
{
    if outcome_uncertain.load(Ordering::Acquire) {
        anyhow::bail!(
            "previous lower core-host mutation has an uncertain outcome; restart the application before further mutations"
        );
    }

    let mut reply_guard = MutationReplyGuard::new(outcome_uncertain.clone());
    let result = chimera_panics::catch_recoverable_future(future).await;
    reply_guard.disarm();
    match result {
        Ok(result) => result,
        Err(_) => {
            outcome_uncertain.store(true, Ordering::Release);
            Err(anyhow::anyhow!(
                "{operation} panicked; outcome is uncertain"
            ))
        }
    }
}

impl LocalOperationRegistry {
    pub async fn run<F>(
        &self,
        outcome_uncertain: &AtomicBool,
        is_uncertain: impl Fn() -> bool,
        invalidate_ports: impl Fn(),
        operation: &'static str,
        future: F,
    ) -> anyhow::Result<()>
    where
        F: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        if is_uncertain() {
            anyhow::bail!(
                "previous lower core-host mutation has an uncertain outcome; restart the application before further mutations"
            );
        }
        let id = self.submit(operation, future);
        match self.wait(id, LOCAL_OPERATION_WAIT).await {
            Some(MutationResult::Completed(Ok(()))) => Ok(()),
            Some(MutationResult::Completed(Err(MutationFailure::ProfileCheck(error)))) => {
                Err(anyhow::Error::new(error))
            }
            Some(MutationResult::Completed(Err(MutationFailure::Core(error)))) => {
                if is_uncertain() {
                    invalidate_ports();
                }
                Err(anyhow::Error::new(error))
            }
            Some(MutationResult::Completed(Err(MutationFailure::Other(error)))) => {
                if is_uncertain() {
                    invalidate_ports();
                }
                Err(anyhow::anyhow!(error))
            }
            Some(MutationResult::Uncertain(error)) => {
                invalidate_ports();
                outcome_uncertain.store(true, Ordering::Release);
                Err(anyhow::anyhow!(error))
            }
            Some(MutationResult::Running) | None => {
                invalidate_ports();
                outcome_uncertain.store(true, Ordering::Release);
                anyhow::bail!(
                    "{operation} operation {id} did not reach a terminal state within the lower-host wait budget"
                )
            }
        }
    }
}

impl Default for LocalOperationRegistry {
    fn default() -> Self {
        Self::new()
    }
}
