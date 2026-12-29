//! The UI-thread port. Owners that must touch the window server get it
//! injected, so neither they nor the facade name the Tauri event loop.

use snafu::{ResultExt as _, Snafu};
use tokio_util::sync::CancellationToken;

pub type MainThreadTask = Box<dyn FnOnce() + Send + 'static>;

/// What the main thread runs once [`MainThreadHandoff::take_over`] has
/// replaced the event loop.
pub enum MainThreadWork {
    Run(MainThreadTask),
    /// The taker can stop running work.
    Done,
}

/// Main-thread work for when the event loop can no longer run it: a panic
/// hook that holds the main thread takes it over and runs the work itself
/// while it waits for the shutdown, which needs some of it (the hotkey
/// release).
#[derive(Default)]
pub struct MainThreadHandoff {
    taker: parking_lot::Mutex<Option<std::sync::mpsc::Sender<MainThreadWork>>>,
    /// Cancelled by the take-over: what the event loop was given before it
    /// never runs, or panicked running, so its waiters stop waiting.
    lost: tokio_util::sync::CancellationToken,
}

impl MainThreadHandoff {
    /// From now on, work for the main thread arrives on the receiver instead
    /// of the event loop, until the receiver is dropped. The sender is for the
    /// caller's own [`MainThreadWork::Done`].
    pub fn take_over(
        &self,
    ) -> (
        std::sync::mpsc::Sender<MainThreadWork>,
        std::sync::mpsc::Receiver<MainThreadWork>,
    ) {
        let (sender, receiver) = std::sync::mpsc::channel();
        *self.taker.lock() = Some(sender.clone());
        self.lost.cancel();
        (sender, receiver)
    }

    pub fn event_loop_lost(&self) -> tokio_util::sync::CancellationToken {
        self.lost.clone()
    }

    /// Gives `task` to the taker, or back when there is none.
    pub fn hand_over(&self, task: MainThreadTask) -> Result<(), MainThreadTask> {
        match &*self.taker.lock() {
            Some(taker) => taker.send(MainThreadWork::Run(task)).map_err(|error| {
                let MainThreadWork::Run(task) = error.0 else {
                    unreachable!("only a task was sent")
                };
                task
            }),
            None => Err(task),
        }
    }
}

/// Why work could not be run on the UI thread. The event loop's own error is
/// boxed because this module does not name the Tauri runtime.
#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum MainThreadError {
    #[snafu(display("the event loop refused the task"))]
    HandOffToEventLoop {
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[snafu(display("the event loop dropped the task before it finished"))]
    AwaitTaskResult {
        source: tokio::sync::oneshot::error::RecvError,
    },
    #[snafu(display("the event loop stopped before the task finished"))]
    EventLoopLost,
}

/// Runs work on the UI thread. An implementation may run `task` before
/// returning when it is already on that thread (Tauri does).
pub trait MainThreadExecutor: Send + Sync + 'static {
    /// Return the loss signal of the queue that actually accepted this task.
    /// A shutdown taker remains live when the old event loop is already lost.
    fn execute(&self, task: MainThreadTask) -> Result<CancellationToken, MainThreadError>;
}

impl dyn MainThreadExecutor {
    /// Runs `task` on the main thread and returns its result. Errors when the
    /// event loop refuses or drops the task, or is lost before the task ends:
    /// the wait ends then, since a task stranded in a stopped event loop, or
    /// one that panicked there, never answers.
    pub async fn run<T: Send + 'static>(
        &self,
        task: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, MainThreadError> {
        let (done, result) = tokio::sync::oneshot::channel();
        let lost = self.execute(Box::new(move || {
            let _ = done.send(task());
        }))?;
        tokio::select! {
            biased;
            result = result => result.context(AwaitTaskResultSnafu),
            () = lost.cancelled() => EventLoopLostSnafu.fail(),
        }
    }
}

/// Runs every task on the calling thread, which is what Tauri does when the
/// caller is already on the main thread.
#[cfg(test)]
pub struct InlineMainThread;

#[cfg(test)]
impl MainThreadExecutor for InlineMainThread {
    fn execute(&self, task: MainThreadTask) -> Result<CancellationToken, MainThreadError> {
        task();
        Ok(CancellationToken::new())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    use tokio_util::sync::CancellationToken;

    use super::{
        InlineMainThread, MainThreadError, MainThreadExecutor, MainThreadHandoff, MainThreadTask,
        MainThreadWork,
    };

    /// Accepts a task and never runs it, like an event loop that shut down
    /// between the hand-off and its next turn.
    struct DroppingMainThread;

    impl MainThreadExecutor for DroppingMainThread {
        fn execute(&self, task: MainThreadTask) -> Result<CancellationToken, MainThreadError> {
            drop(task);
            Ok(CancellationToken::new())
        }
    }

    #[tokio::test]
    async fn run_returns_the_task_result() {
        let executor: Arc<dyn MainThreadExecutor> = Arc::new(InlineMainThread);

        assert_eq!(executor.run(|| 42).await.expect("the task ran"), 42);
    }

    /// Keeps every task without running it, like an event loop that has
    /// stopped turning, until it is lost.
    #[derive(Default)]
    struct StrandingMainThread {
        stranded: std::sync::Mutex<Vec<Box<dyn FnOnce() + Send + 'static>>>,
        lost: CancellationToken,
    }

    impl MainThreadExecutor for StrandingMainThread {
        fn execute(&self, task: MainThreadTask) -> Result<CancellationToken, MainThreadError> {
            self.stranded.lock().unwrap().push(task);
            Ok(self.lost.clone())
        }
    }

    #[tokio::test]
    async fn a_task_stranded_in_a_lost_event_loop_stops_its_wait() {
        let executor = Arc::new(StrandingMainThread::default());
        let run: Arc<dyn MainThreadExecutor> = executor.clone();
        let mut waiting = std::pin::pin!(run.run(|| 42));
        assert!(futures::poll!(waiting.as_mut()).is_pending());
        assert_eq!(
            executor.stranded.lock().unwrap().len(),
            1,
            "one task queued"
        );
        executor.lost.cancel();
        let answer = futures::poll!(waiting.as_mut());
        assert!(
            matches!(
                answer,
                std::task::Poll::Ready(Err(MainThreadError::EventLoopLost))
            ),
            "{answer:?}"
        );
        assert_eq!(executor.stranded.lock().unwrap().len(), 1, "never run");
    }

    #[tokio::test]
    async fn run_fails_when_the_event_loop_drops_the_task() {
        let executor: Arc<dyn MainThreadExecutor> = Arc::new(DroppingMainThread);

        let error = executor
            .run(|| 42)
            .await
            .expect_err("a task that never ran has no result");

        assert!(
            matches!(error, MainThreadError::AwaitTaskResult { .. }),
            "{error}"
        );
    }

    #[test]
    fn work_goes_to_the_taker_only_once_it_has_taken_over() {
        let handoff = MainThreadHandoff::default();
        let ran = Arc::new(AtomicBool::new(false));
        let task = {
            let ran = ran.clone();
            Box::new(move || ran.store(true, Ordering::SeqCst))
        };

        let task = handoff
            .hand_over(task)
            .expect_err("with no taker the work goes back to the event loop");
        assert!(!handoff.lost.is_cancelled());

        let (_done, work) = handoff.take_over();
        assert!(handoff.lost.is_cancelled(), "the earlier work is lost");
        assert!(handoff.hand_over(task).is_ok(), "the taker gets the work");
        let Ok(MainThreadWork::Run(task)) = work.try_recv() else {
            panic!("the taker received the work");
        };
        task();
        assert!(ran.load(Ordering::SeqCst));
    }
}
