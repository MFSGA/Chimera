//! Runs main-thread work through the Tauri event loop or its shutdown handoff.

use snafu::ResultExt as _;
use tokio_util::sync::CancellationToken;

use crate::desktop::main_thread::{
    HandOffToEventLoopSnafu, MainThreadError, MainThreadExecutor, MainThreadHandoff, MainThreadTask,
};

/// Runs work on the main thread: at once when already there, through the
/// handoff's taker once there is one, and through the Tauri event loop
/// otherwise.
#[derive(Clone)]
pub struct TauriMainThread<R: tauri::Runtime = tauri::Wry> {
    app_handle: tauri::AppHandle<R>,
    handoff: std::sync::Arc<MainThreadHandoff>,
}

impl<R: tauri::Runtime> TauriMainThread<R> {
    pub fn new(
        app_handle: tauri::AppHandle<R>,
        handoff: std::sync::Arc<MainThreadHandoff>,
    ) -> Self {
        Self {
            app_handle,
            handoff,
        }
    }
}

impl<R: tauri::Runtime> MainThreadExecutor for TauriMainThread<R> {
    fn execute(&self, task: MainThreadTask) -> Result<CancellationToken, MainThreadError> {
        if crate::utils::main_thread::is_main_thread() {
            task();
            return Ok(CancellationToken::new());
        }
        match self.handoff.hand_over(task) {
            Ok(()) => Ok(CancellationToken::new()),
            Err(task) => {
                let lost = self.handoff.event_loop_lost();
                if lost.is_cancelled() {
                    return Err(MainThreadError::EventLoopLost);
                }
                self.app_handle
                    .run_on_main_thread(task)
                    .boxed()
                    .context(HandOffToEventLoopSnafu)?;
                Ok(lost)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::main_thread::MainThreadWork;
    use std::sync::Arc;

    #[tokio::test]
    async fn an_accepted_cleanup_task_waits_for_the_takers_result() {
        let app = tauri::test::mock_app();
        let handoff = Arc::new(MainThreadHandoff::default());
        let executor: Arc<dyn MainThreadExecutor> =
            Arc::new(TauriMainThread::new(app.handle().clone(), handoff.clone()));
        let (_done, work) = handoff.take_over();
        let mut waiting = std::pin::pin!(executor.run(|| 42));
        let first = futures::poll!(waiting.as_mut());
        let MainThreadWork::Run(task) = work.try_recv().expect("accepted by the shutdown taker")
        else {
            panic!("unexpected end of shutdown work");
        };
        assert!(
            first.is_pending(),
            "accepted work reported a result before execution {first:?}"
        );
        task();
        assert_eq!(waiting.await.unwrap(), 42);
    }

    #[tokio::test]
    async fn losing_the_taker_drops_queued_work_and_refuses_a_later_task() {
        let app = tauri::test::mock_app();
        let handoff = Arc::new(MainThreadHandoff::default());
        let executor: Arc<dyn MainThreadExecutor> =
            Arc::new(TauriMainThread::new(app.handle().clone(), handoff.clone()));
        let (_done, work) = handoff.take_over();
        let mut waiting = std::pin::pin!(executor.run(|| 42));
        assert!(futures::poll!(waiting.as_mut()).is_pending());
        drop(work);
        assert!(matches!(
            waiting.await,
            Err(MainThreadError::AwaitTaskResult { .. })
        ));
        let late = executor
            .run(|| panic!("a stopped UI must not run new work"))
            .await;
        assert!(matches!(late, Err(MainThreadError::EventLoopLost)));
    }
}
