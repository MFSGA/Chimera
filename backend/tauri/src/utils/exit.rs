//! The exit boundary: every `ExitRequested` Tauri raises is decided here, on
//! the main thread, without blocking it. A shutdown runs on a task of its own
//! and asks Tauri to exit again once every owner has finished.
use std::future::Future;

#[cfg(desktop)]
use chimera_single_instance::instance::Primary;
use tauri::{AppHandle, ExitRequestApi, Manager, RESTART_EXIT_CODE, process::current_binary};

use crate::client::ChimeraClient;

/// What the app does once its owners have shut down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitIntent {
    Exit(i32),
    /// Starts the relauncher, then exits with 0.
    Restart,
}

impl ExitIntent {
    fn code(self) -> i32 {
        match self {
            Self::Exit(code) => code,
            Self::Restart => 0,
        }
    }
}

/// What the boundary does with one `ExitRequested`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitDecision {
    /// The app keeps running: the tray holds it, or a shutdown is under way.
    Prevent,
    /// The app keeps running and the shutdown starts; its end exits the app.
    Shutdown,
    /// The exit goes through, after starting the relauncher if a restart was
    /// asked for once the owners had already shut down.
    Allow { relaunch: bool },
    /// A restart Tauri does not let the app hold: it goes through without the
    /// shutdown.
    AllowUncleaned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExitPhase {
    Running,
    Stopping,
    /// Every owner has shut down.
    Finished,
    /// Lost the task that was stopping owners. Never claim clean shutdown.
    Failed,
}

/// Where each exit request goes (plan §3.4). Pure: the boundary acts on the
/// decisions.
#[derive(Debug)]
pub struct ExitGate {
    phase: ExitPhase,
    /// The code the shutdown started with.
    code: i32,
    /// A restart was asked for and no relauncher has been started for it.
    restart: bool,
    session_ending: bool,
}

impl Default for ExitGate {
    fn default() -> Self {
        Self {
            phase: ExitPhase::Running,
            code: 0,
            restart: false,
            session_ending: false,
        }
    }
}

impl ExitGate {
    pub fn on_exit_requested(&mut self, code: Option<i32>) -> ExitDecision {
        match (self.phase, code) {
            (_, None) => ExitDecision::Prevent,
            (ExitPhase::Finished, Some(RESTART_EXIT_CODE)) => {
                ExitDecision::Allow { relaunch: false }
            }
            (ExitPhase::Finished, Some(_)) => ExitDecision::Allow {
                relaunch: std::mem::take(&mut self.restart) && !self.session_ending,
            },
            (_, Some(RESTART_EXIT_CODE)) => ExitDecision::AllowUncleaned,
            (ExitPhase::Failed, Some(1)) => ExitDecision::Allow { relaunch: false },
            (ExitPhase::Stopping | ExitPhase::Failed, Some(_)) => ExitDecision::Prevent,
            (ExitPhase::Running, Some(code)) => {
                self.phase = ExitPhase::Stopping;
                self.code = code;
                ExitDecision::Shutdown
            }
        }
    }

    /// Records that the app should relaunch once it has shut down.
    pub fn request_restart(&mut self) {
        if self.phase != ExitPhase::Failed {
            self.restart = true;
        }
    }

    /// Clears any pending relaunch, for example when an elevated launch replaces this
    /// instance while a restart is already stopping owners.
    pub fn cancel_restart(&mut self) {
        self.restart = false;
    }

    /// Suppresses relaunching for the rest of this process's lifetime.
    #[cfg(any(windows, test))]
    pub fn mark_session_end(&mut self) {
        self.session_ending = true;
    }

    /// The shutdown has ended and the app is about to exit: takes what it
    /// ends with.
    pub fn finish(&mut self) -> ExitIntent {
        self.phase = ExitPhase::Finished;
        match std::mem::take(&mut self.restart) && !self.session_ending {
            true => ExitIntent::Restart,
            false => ExitIntent::Exit(self.code),
        }
    }

    fn fail(&mut self) -> ExitIntent {
        self.phase = ExitPhase::Failed;
        self.restart = false;
        ExitIntent::Exit(1)
    }

    /// The owners have shut down for a caller that ends the process itself;
    /// the app keeps running until then.
    pub fn cleaned_up(&mut self) -> bool {
        // An installer can outlive its owner. Its independent completion
        // must never release the original exit or erase a failed drain.
        match self.phase {
            ExitPhase::Running | ExitPhase::Finished => {
                self.phase = ExitPhase::Finished;
                true
            }
            ExitPhase::Stopping | ExitPhase::Failed => false,
        }
    }

    pub fn has_shut_down(&self) -> bool {
        self.phase == ExitPhase::Finished
    }
}

/// The exit boundary's state, managed by Tauri.
#[derive(Debug)]
pub struct ExitBoundary {
    /// Outlive listener tasks so a failed accept loop cannot release a live writer.
    #[cfg(desktop)]
    primary: Option<std::sync::Arc<Primary>>,
    gate: parking_lot::Mutex<ExitGate>,
    /// Signals once shutdown begins so the instance listener stops delivering launches.
    shutdown: tokio::sync::watch::Sender<bool>,
}

impl Default for ExitBoundary {
    fn default() -> Self {
        let (shutdown, _) = tokio::sync::watch::channel(false);
        Self {
            #[cfg(desktop)]
            primary: None,
            gate: parking_lot::Mutex::new(ExitGate::default()),
            shutdown,
        }
    }
}

impl ExitBoundary {
    #[cfg(desktop)]
    pub(crate) fn with_primary(primary: std::sync::Arc<Primary>) -> Self {
        Self {
            primary: Some(primary),
            ..Self::default()
        }
    }

    pub fn request_restart(&self) {
        self.gate.lock().request_restart();
    }

    pub fn cancel_restart(&self) {
        self.gate.lock().cancel_restart();
    }

    /// Subscribes to the one-shot transition into shutdown.
    pub fn subscribe_shutdown(&self) -> tokio::sync::watch::Receiver<bool> {
        self.shutdown.subscribe()
    }

    pub(crate) fn notify_shutdown(&self) {
        // The watch task might not be polled before the next peer connects.
        // Make the wire acknowledgement truthful before notifying that task.
        #[cfg(desktop)]
        if let Some(primary) = &self.primary {
            primary.begin_shutdown();
        }
        self.shutdown.send_replace(true);
    }

    #[cfg(any(windows, test))]
    pub(crate) fn mark_session_end(&self) {
        self.gate.lock().mark_session_end();
    }

    /// A failed updater cleanup leaves the app running. Only a successful
    /// cleanup can unlock installation and permanently stop accepting launches.
    fn finish_external_cleanup(&self, cleanup: anyhow::Result<()>) -> anyhow::Result<()> {
        cleanup?;
        self.notify_shutdown();
        anyhow::ensure!(
            self.gate.lock().cleaned_up(),
            "application shutdown is already in progress or failed"
        );
        Ok(())
    }
}

/// Decides one `RunEvent::ExitRequested`. Runs on the main thread and never
/// waits there.
pub fn on_exit_requested(app_handle: &AppHandle, code: Option<i32>, api: &ExitRequestApi) {
    let decision = app_handle
        .state::<ExitBoundary>()
        .gate
        .lock()
        .on_exit_requested(code);
    match decision {
        ExitDecision::Prevent => api.prevent_exit(),
        ExitDecision::Shutdown => {
            api.prevent_exit();
            start_shutdown(app_handle);
        }
        ExitDecision::Allow { relaunch } => {
            if relaunch {
                spawn_relauncher(app_handle);
            }
        }
        ExitDecision::AllowUncleaned => {
            tracing::warn!("restarting before the shutdown finished: Tauri cannot hold a restart")
        }
    }
}

/// Starts the one wait that ends the app: once every owner has shut down it
/// exits again, and that exit goes through.
fn start_shutdown(app_handle: &AppHandle) {
    app_handle.state::<ExitBoundary>().notify_shutdown();
    let (client, partial) = prepare_shutdown(app_handle);
    let drain = drain_shutdown_owners(client, partial);
    let cleanup_handle = app_handle.clone();
    let shutdown = tauri::async_runtime::spawn(async move {
        tracing::debug!("waiting for application shutdown owners");
        if let Err(error) = drain.await {
            tracing::error!(%error, "application shutdown owner failed to stop the core");
        }
        tracing::debug!("application shutdown owners drained");
        if let Err(error) = crate::utils::help::cleanup_processes_async(&cleanup_handle).await {
            tracing::error!(%error, "application cleanup failed during exit");
        }
    });
    let app_handle = app_handle.clone();
    tauri::async_runtime::spawn(async move {
        let intent = finish_shutdown(&app_handle.state::<ExitBoundary>(), shutdown).await;
        tracing::debug!(
            exit_code = intent.code(),
            ?intent,
            "releasing application exit gate"
        );
        #[cfg(windows)]
        if has_shut_down(&app_handle) {
            crate::shutdown_hook::set_ready_for_shutdown();
        }
        if intent == ExitIntent::Restart {
            spawn_relauncher(&app_handle);
        }
        app_handle.exit(intent.code());
    });
}

// A fatal worker hook can request exit before its own task has unwound.
// While Stopping that event is held, so a separate waiter must release
// the gate even if the shutdown task itself panics or is cancelled.
async fn finish_shutdown(
    boundary: &ExitBoundary,
    shutdown: tauri::async_runtime::JoinHandle<()>,
) -> ExitIntent {
    match shutdown.await {
        Ok(()) => boundary.gate.lock().finish(),
        Err(_) => {
            tracing::error!("application shutdown task ended before completing cleanup");
            boundary.gate.lock().fail()
        }
    }
}

/// Drains application-owned work for a caller such as the updater installer,
/// which may end the process without producing a Tauri exit event.
pub async fn shutdown_before_exit(app_handle: &AppHandle) -> anyhow::Result<()> {
    let (client, partial) = prepare_shutdown(app_handle);
    drain_shutdown_owners(client, partial).await?;
    let result = crate::utils::help::cleanup_processes_async(app_handle).await;
    app_handle
        .state::<ExitBoundary>()
        .finish_external_cleanup(result)?;
    #[cfg(windows)]
    crate::shutdown_hook::set_ready_for_shutdown();
    Ok(())
}

/// Synchronous counterpart for callers that must block before ending the
/// process. Prefer [`shutdown_before_exit`] when the caller can await.
pub fn shutdown_before_exit_blocking(app_handle: &AppHandle) -> anyhow::Result<()> {
    let shutdown = shutdown_before_exit(app_handle);
    if tokio::runtime::Handle::try_current().is_ok() {
        tokio::task::block_in_place(|| tauri::async_runtime::block_on(shutdown))
    } else {
        tauri::async_runtime::block_on(shutdown)
    }
}

/// Shuts the app down from the main thread while the event loop on it can no
/// longer run, as after a panic there: the work owners send to the main thread
/// runs here instead, until every owner has finished. The final window
/// geometry is not saved, since reading it is work for that event loop.
#[cfg(desktop)]
pub fn shutdown_on_main_thread<R: tauri::Runtime>(app_handle: &AppHandle<R>) {
    let client = app_handle
        .try_state::<ChimeraClient>()
        .map(|state| state.inner().clone());
    let partial = app_handle
        .try_state::<crate::setup::StartupOwners>()
        .map(|state| state.inner().clone());
    if client.is_none() && partial.is_none() {
        return;
    }
    let (done, work) = app_handle
        .state::<std::sync::Arc<crate::desktop::main_thread::MainThreadHandoff>>()
        .take_over();
    app_handle.state::<ExitBoundary>().notify_shutdown();
    let drain = drain_shutdown_owners(client, partial);
    tauri::async_runtime::spawn(async move {
        if let Err(error) = drain.await {
            tracing::error!(%error, "application shutdown owner failed to stop the core");
        }
        let _ = done.send(crate::desktop::main_thread::MainThreadWork::Done);
    });
    if run_shutdown_work(
        work,
        std::time::Instant::now() + std::time::Duration::from_secs(30),
    ) {
        #[cfg(windows)]
        crate::shutdown_hook::set_ready_for_shutdown();
    } else {
        tracing::error!("main-thread shutdown did not finish before the panic exit deadline");
    }
    app_handle.cleanup_before_exit();
}

// The handoff keeps a sender even if the drain is dropped before it
// signals Done. Never wait forever for that task on a dead event loop.
#[cfg(desktop)]
fn run_shutdown_work(
    work: std::sync::mpsc::Receiver<crate::desktop::main_thread::MainThreadWork>,
    deadline: std::time::Instant,
) -> bool {
    use crate::desktop::main_thread::MainThreadWork;

    while let Some(remaining) = deadline.checked_duration_since(std::time::Instant::now()) {
        match work.recv_timeout(remaining) {
            Ok(MainThreadWork::Run(task)) => task(),
            Ok(MainThreadWork::Done) => return true,
            Err(_) => break,
        }
    }
    false
}

pub fn has_shut_down(app_handle: &AppHandle) -> bool {
    app_handle
        .state::<ExitBoundary>()
        .gate
        .lock()
        .has_shut_down()
}

/// Select the composed client after successful setup, or the partial owners
/// retained by the composition root after a startup failure (as in ref).
fn prepare_shutdown(
    app_handle: &AppHandle,
) -> (Option<ChimeraClient>, Option<crate::setup::StartupOwners>) {
    let client = app_handle
        .try_state::<ChimeraClient>()
        .map(|state| state.inner().clone());
    if client.is_some() {
        if let Err(error) = crate::window::save_window_geometries(app_handle) {
            tracing::warn!(%error, "failed to queue final window geometry before shutdown");
        }
    }
    let partial = app_handle
        .try_state::<crate::setup::StartupOwners>()
        .map(|state| state.inner().clone());
    (client, partial)
}

/// Selects the composed client or partial startup owners, cancels synchronously,
/// and returns their drain so the event loop stays available during cleanup.
pub(crate) fn drain_shutdown_owners(
    client: Option<ChimeraClient>,
    partial: Option<crate::setup::StartupOwners>,
) -> impl Future<Output = anyhow::Result<()>> + Send + 'static {
    let owner = match client {
        Some(client) => Some(ShutdownOwner::Client(client)),
        None => partial.map(ShutdownOwner::Partial),
    };
    match &owner {
        Some(ShutdownOwner::Client(client)) => client.request_shutdown(),
        Some(ShutdownOwner::Partial(owners)) => owners.request_shutdown(),
        None => {}
    }
    async move {
        if let Some(owner) = owner {
            owner.wait_shutdown().await?;
        }
        Ok(())
    }
}

enum ShutdownOwner {
    Client(ChimeraClient),
    Partial(crate::setup::StartupOwners),
}

impl ShutdownOwner {
    async fn wait_shutdown(&self) -> anyhow::Result<()> {
        match self {
            Self::Client(client) => client.wait_shutdown().await,
            Self::Partial(owners) => {
                owners.wait_shutdown().await;
                Ok(())
            }
        }
    }
}

pub(crate) fn relaunch_args(
    args: impl Iterator<Item = std::ffi::OsString>,
) -> impl Iterator<Item = std::ffi::OsString> {
    ["launch", "--"]
        .into_iter()
        .map(std::ffi::OsString::from)
        .chain(args.skip(1))
}

/// The relay must outlive this process. Keep arguments in their native
/// representation and never log a URL or a subscription token.
fn spawn_relauncher(app_handle: &AppHandle) {
    let spawned = current_binary(&app_handle.env()).and_then(|path| {
        std::process::Command::new(path)
            .args(relaunch_args(std::env::args_os()))
            .spawn()
    });
    if let Err(error) = spawned {
        tracing::error!(%error, "failed to start application relauncher");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(desktop)]
    #[tokio::test]
    async fn a_panicking_shutdown_task_cannot_strand_exit_or_relaunch() {
        use crate::desktop::test_process;
        use std::sync::Arc;

        const CASE: &str =
            "utils::exit::tests::a_panicking_shutdown_task_cannot_strand_exit_or_relaunch";
        const MARKER: &str = "failed exit allowed without relaunch";
        let Some(mode) = test_process::mode(CASE) else {
            test_process::run(CASE, "lost-drain", 0, MARKER).await;
            return;
        };
        assert_eq!(mode, "lost-drain");

        let boundary = Arc::new(ExitBoundary::default());
        boundary.request_restart();
        assert_eq!(
            boundary.gate.lock().on_exit_requested(Some(0)),
            ExitDecision::Shutdown
        );
        let (sent, received) = std::sync::mpsc::channel();
        chimera_panics::setup_panic_hook({
            let boundary = boundary.clone();
            move |_| {
                let _ = sent.send(boundary.gate.lock().on_exit_requested(Some(1)));
            }
        });
        let shutdown = tauri::async_runtime::spawn(async {
            panic!("simulated lost shutdown task");
        });
        let intent = finish_shutdown(&boundary, shutdown).await;
        drop(std::panic::take_hook());
        assert_eq!(intent, ExitIntent::Exit(1));
        assert_eq!(
            received.try_iter().collect::<Vec<_>>(),
            [ExitDecision::Prevent]
        );
        let mut gate = boundary.gate.lock();
        assert!(!gate.has_shut_down());
        assert!(!gate.restart);
        gate.request_restart();
        assert_eq!(gate.on_exit_requested(Some(0)), ExitDecision::Prevent);
        assert_eq!(
            gate.on_exit_requested(Some(intent.code())),
            ExitDecision::Allow { relaunch: false }
        );
        println!("{MARKER}");
    }

    #[tokio::test]
    async fn relaunch_stays_pending_until_the_original_shutdown_completes() {
        let boundary = ExitBoundary::default();
        *boundary.gate.lock() = stopping();
        let (release, wait) = tokio::sync::oneshot::channel();
        let shutdown = tauri::async_runtime::spawn(async move {
            wait.await.unwrap();
        });
        let mut completion = std::pin::pin!(finish_shutdown(&boundary, shutdown));
        assert!(futures::poll!(&mut completion).is_pending());
        boundary.request_restart();
        assert_eq!(
            boundary.gate.lock().on_exit_requested(Some(0)),
            ExitDecision::Prevent
        );
        release.send(()).unwrap();
        assert_eq!(
            tokio::time::timeout(std::time::Duration::from_secs(2), completion)
                .await
                .unwrap(),
            ExitIntent::Restart,
        );
        let mut gate = boundary.gate.lock();
        assert!(gate.has_shut_down());
        assert_eq!(
            gate.on_exit_requested(Some(0)),
            ExitDecision::Allow { relaunch: false }
        );
    }

    #[tokio::test]
    async fn external_cleanup_cannot_finish_an_active_shutdown() {
        let boundary = ExitBoundary::default();
        *boundary.gate.lock() = stopping();
        boundary.request_restart();
        let cleanup = boundary.finish_external_cleanup(Ok(()));
        let mut gate = boundary.gate.lock();
        let decision = gate.on_exit_requested(Some(1));
        assert_eq!(
            (cleanup.is_err(), gate.has_shut_down(), decision),
            (true, false, ExitDecision::Prevent),
        );
        assert_eq!(gate.finish(), ExitIntent::Restart);
    }

    #[tokio::test]
    async fn external_cleanup_cannot_revive_a_failed_shutdown() {
        let boundary = ExitBoundary::default();
        *boundary.gate.lock() = stopping();
        let shutdown = tauri::async_runtime::spawn(std::future::pending::<()>());
        shutdown.abort();
        let intent = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            finish_shutdown(&boundary, shutdown),
        )
        .await
        .unwrap();
        boundary.request_restart();
        let cleanup = boundary.finish_external_cleanup(Ok(()));
        let mut gate = boundary.gate.lock();
        assert!(!gate.restart);
        let decision = gate.on_exit_requested(Some(intent.code()));
        assert_eq!(
            (cleanup.is_err(), gate.has_shut_down(), decision),
            (true, false, ExitDecision::Allow { relaunch: false }),
        );
    }

    #[tokio::test]
    async fn a_cancelled_shutdown_is_not_a_successful_cleanup() {
        let boundary = ExitBoundary::default();
        *boundary.gate.lock() = stopping();
        boundary.request_restart();
        let shutdown = tauri::async_runtime::spawn(std::future::pending::<()>());
        shutdown.abort();
        let intent = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            finish_shutdown(&boundary, shutdown),
        )
        .await
        .unwrap();
        assert_eq!(intent, ExitIntent::Exit(1));
        let mut gate = boundary.gate.lock();
        assert!(!gate.has_shut_down());
        assert_eq!(
            gate.on_exit_requested(Some(intent.code())),
            ExitDecision::Allow { relaunch: false }
        );
    }

    #[cfg(desktop)]
    #[test]
    fn abandoned_drain_cannot_hold_the_panic_exit_loop_forever() {
        use crate::desktop::main_thread::MainThreadHandoff;
        use std::time::Instant;

        let handoff = MainThreadHandoff::default();
        let (done, work) = handoff.take_over();
        drop(done);
        // The handoff still holds the other sender, even with no owners left.
        assert!(matches!(
            work.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Empty)
        ));
        let (finished, result) = std::sync::mpsc::channel();
        let waiting = std::thread::spawn(move || {
            let _ = finished.send(run_shutdown_work(work, Instant::now()));
        });
        let stopped = result.recv_timeout(std::time::Duration::from_secs(2));
        drop(handoff);
        waiting.join().unwrap();
        assert_eq!(stopped, Ok(false));
    }

    #[tokio::test]
    async fn partial_startup_owner_drains_after_exit_boundary_cancels_it() {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };

        // Initial: no composed client exists; a partial owner has a tracked
        // task. Operation: the ref-style exit boundary selects that owner.
        // Expected: cancellation occurs before the returned drain resolves.
        let partial = crate::setup::StartupOwners::default();
        let finished = Arc::new(AtomicBool::new(false));
        let task_finished = finished.clone();
        let shutdown = partial.shutdown.clone();
        partial.tasks.spawn(async move {
            shutdown.cancelled().await;
            task_finished.store(true, Ordering::SeqCst);
        });

        let drain = drain_shutdown_owners(None, Some(partial.clone()));
        assert!(partial.shutdown.is_cancelled());
        tokio::time::timeout(std::time::Duration::from_secs(2), drain)
            .await
            .expect("a partial owner must drain after shutdown")
            .unwrap();
        assert!(finished.load(Ordering::SeqCst));
    }

    fn stopping() -> ExitGate {
        let mut gate = ExitGate::default();
        assert_eq!(gate.on_exit_requested(Some(0)), ExitDecision::Shutdown);
        gate
    }

    fn finished() -> ExitGate {
        let mut gate = stopping();
        assert_eq!(gate.finish(), ExitIntent::Exit(0));
        gate
    }

    #[test]
    fn each_request_goes_to_the_expected_exit_phase() {
        let mut running = ExitGate::default();
        assert_eq!(running.on_exit_requested(None), ExitDecision::Prevent);
        assert_eq!(
            running.on_exit_requested(Some(RESTART_EXIT_CODE)),
            ExitDecision::AllowUncleaned
        );
        assert_eq!(running.on_exit_requested(Some(3)), ExitDecision::Shutdown);

        let mut stopping = stopping();
        assert_eq!(stopping.on_exit_requested(None), ExitDecision::Prevent);
        assert_eq!(
            stopping.on_exit_requested(Some(RESTART_EXIT_CODE)),
            ExitDecision::AllowUncleaned
        );
        assert_eq!(stopping.on_exit_requested(Some(1)), ExitDecision::Prevent);

        let mut finished = finished();
        assert_eq!(finished.on_exit_requested(None), ExitDecision::Prevent);
        assert_eq!(
            finished.on_exit_requested(Some(RESTART_EXIT_CODE)),
            ExitDecision::Allow { relaunch: false }
        );
        assert_eq!(
            finished.on_exit_requested(Some(0)),
            ExitDecision::Allow { relaunch: false }
        );
    }

    #[test]
    fn shutdown_ends_with_the_code_that_started_it() {
        let mut gate = ExitGate::default();
        assert_eq!(gate.on_exit_requested(Some(1)), ExitDecision::Shutdown);
        assert_eq!(gate.on_exit_requested(Some(0)), ExitDecision::Prevent);
        assert_eq!(gate.finish(), ExitIntent::Exit(1));
    }

    #[test]
    fn a_restart_requested_before_shutdown_relaunches_once() {
        let mut gate = ExitGate::default();
        gate.request_restart();
        assert_eq!(gate.on_exit_requested(Some(0)), ExitDecision::Shutdown);
        assert_eq!(gate.finish(), ExitIntent::Restart);
        assert_eq!(
            gate.on_exit_requested(Some(0)),
            ExitDecision::Allow { relaunch: false }
        );

        let mut stopping = stopping();
        stopping.request_restart();
        assert_eq!(stopping.on_exit_requested(Some(0)), ExitDecision::Prevent);
        assert_eq!(stopping.finish(), ExitIntent::Restart);
    }

    #[test]
    fn failed_external_cleanup_does_not_unlock_exit_or_install() {
        let boundary = ExitBoundary::default();
        let listener = boundary.subscribe_shutdown();
        let failure = boundary
            .finish_external_cleanup(Err(anyhow::anyhow!("core shutdown failed")))
            .unwrap_err();
        assert_eq!(failure.to_string(), "core shutdown failed");
        assert!(
            !*listener.borrow(),
            "the running app must still accept launches"
        );
        let mut gate = boundary.gate.lock();
        assert!(!gate.has_shut_down());
        assert_eq!(gate.on_exit_requested(Some(0)), ExitDecision::Shutdown);
    }

    #[test]
    fn a_restart_after_external_cleanup_relaunches_on_the_next_exit() {
        let boundary = ExitBoundary::default();
        let listener = boundary.subscribe_shutdown();
        assert!(!boundary.gate.lock().has_shut_down());
        boundary.finish_external_cleanup(Ok(())).unwrap();
        assert!(*listener.borrow());
        let mut gate = boundary.gate.lock();
        assert!(gate.has_shut_down());
        assert_eq!(gate.on_exit_requested(None), ExitDecision::Prevent);
        gate.request_restart();
        assert_eq!(
            gate.on_exit_requested(Some(0)),
            ExitDecision::Allow { relaunch: true }
        );
        assert_eq!(
            gate.on_exit_requested(Some(0)),
            ExitDecision::Allow { relaunch: false }
        );
    }

    #[test]
    fn a_session_end_suppresses_restart_before_and_during_shutdown() {
        for session_first in [false, true] {
            let mut gate = ExitGate::default();
            if session_first {
                gate.mark_session_end();
            }
            gate.request_restart();
            assert_eq!(gate.on_exit_requested(Some(0)), ExitDecision::Shutdown);
            gate.mark_session_end();
            assert_eq!(gate.finish(), ExitIntent::Exit(0));
            gate.request_restart();
            assert_eq!(
                gate.on_exit_requested(Some(0)),
                ExitDecision::Allow { relaunch: false }
            );
        }
    }

    #[test]
    fn a_confirmed_session_end_suppresses_restart_through_the_real_boundary() {
        use crate::shutdown_hook::ExitTrigger;
        use chimera_utils::process::{AtomicStopStrategy, StopStrategy};
        use std::sync::atomic::Ordering;

        for finished in [false, true] {
            let boundary = ExitBoundary::default();
            let mut stopped = boundary.subscribe_shutdown();
            let strategy = AtomicStopStrategy::new(StopStrategy::default());
            if finished {
                boundary.finish_external_cleanup(Ok(())).unwrap();
            }
            boundary.request_restart();
            let action = std::cell::Cell::new(None);
            ExitTrigger::SessionEnd.request_exit(
                &strategy,
                || boundary.mark_session_end(),
                || {
                    action.set(Some(boundary.gate.lock().on_exit_requested(Some(0))));
                },
            );
            assert_eq!(strategy.load(Ordering::Acquire), StopStrategy::Kill);
            if finished {
                assert_eq!(action.get(), Some(ExitDecision::Allow { relaunch: false }));
            } else {
                assert_eq!(action.get(), Some(ExitDecision::Shutdown));
                boundary.notify_shutdown();
                assert_eq!(boundary.gate.lock().finish(), ExitIntent::Exit(0));
            }
            assert!(*stopped.borrow_and_update());
            boundary.request_restart();
            assert_eq!(
                boundary.gate.lock().on_exit_requested(Some(0)),
                ExitDecision::Allow { relaunch: false }
            );
        }
    }

    #[test]
    fn cancelling_restart_during_shutdown_exits_without_relaunching() {
        let mut gate = ExitGate::default();
        gate.request_restart();
        assert_eq!(gate.on_exit_requested(Some(0)), ExitDecision::Shutdown);
        gate.cancel_restart();
        assert_eq!(gate.finish(), ExitIntent::Exit(0));
    }

    #[test]
    fn startup_and_running_listeners_both_observe_shutdown() {
        let boundary = ExitBoundary::default();
        let listener = boundary.subscribe_shutdown();
        assert!(!*listener.borrow());
        boundary.notify_shutdown();
        assert!(*listener.borrow());
        assert!(*boundary.subscribe_shutdown().borrow());
    }
}
