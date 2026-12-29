use super::*;
use crate::{
    adapters::main_thread::TauriMainThread,
    desktop::main_thread::{MainThreadExecutor, MainThreadHandoff},
    desktop::test_process,
    setup::StartupOwners,
    utils::exit::ExitBoundary,
};
use chimera_config::application::I18nLanguage;
use std::{
    ffi::OsString,
    sync::{Arc, Mutex},
};
use tauri::{Manager, test::MockRuntime};

#[test]
fn panic_dialog_accepts_the_parent_language_and_keeps_the_private_flag_strict() {
    let parse = |args: &[&str]| {
        reporter_language(PANIC_DIALOG, REPORTER_FLAG, args.iter().map(OsString::from))
    };
    assert_eq!(parse(&[REPORTER_FLAG]), Some(Ok(None)));
    assert_eq!(parse(&[REPORTER_FLAG, "extra"]), Some(Err(())));
    assert_eq!(parse(&["launch", "--", PANIC_DIALOG]), None);
    assert_eq!(parse(&["startup-failed"]), None);
    assert_eq!(parse(&[PANIC_DIALOG]), Some(Ok(None)));
    for args in [
        &[PANIC_DIALOG, "--language", "invalid"][..],
        &[PANIC_DIALOG, "--language"],
        &[PANIC_DIALOG, "--unexpected"],
    ] {
        assert_eq!(parse(args), Some(Err(())));
    }
    for (locale, expected, phrase) in [
        ("en", I18nLanguage::English, "Please report"),
        ("ja", I18nLanguage::Japanese, "報告してください"),
        ("ko", I18nLanguage::Korean, "신고해 주세요"),
        ("ru", I18nLanguage::Russian, "сообщите"),
        ("zh-cn", I18nLanguage::SimplifiedChinese, "请将此问题"),
        ("zh-tw", I18nLanguage::TraditionalChinese, "請將此問題"),
    ] {
        assert_eq!(
            parse(&[PANIC_DIALOG, "--language", locale]),
            Some(Ok(Some(expected)))
        );
        let message = rust_i18n::t!("dialog.panic", locale = locale);
        assert!(message.contains(phrase), "{locale} {message}");
        assert!(!message.contains("Nyanpasu"));
    }
}

// Only the isolated test binary may install the process hook or exit with 1.
// Require a marker as well as the status so a stale test name cannot pass.
#[tokio::test]
async fn panic_exit_drains_the_main_thread_and_lets_a_worker_unwind() {
    const CASE: &str =
        "panic_reporter::tests::panic_exit_drains_the_main_thread_and_lets_a_worker_unwind";
    if let Some(mode) = test_process::mode(CASE) {
        match mode.as_str() {
            "early" => {
                println!("panic before setup");
                exit_after_panic::<MockRuntime>(
                    None,
                    false,
                    || Ok(()),
                    || unreachable!(),
                    |_, _| unreachable!(),
                );
            }
            "worker" | "reporter-failed" => worker_panic(mode == "reporter-failed"),
            "partial" | "client" => {
                // Construct and run the simulated event loop outside the
                // test runtime. Owners run on Tauri's separate runtime.
                std::thread::spawn(move || main_thread_panic(mode == "client"))
                    .join()
                    .unwrap();
            }
            _ => panic!("unknown panic fixture"),
        }
        return;
    }
    for (mode, status, marker) in [
        ("early", 1, "panic before setup"),
        ("reporter-failed", 0, "exit requested and worker unwound"),
        ("worker", 0, "exit requested and worker unwound"),
        (
            "partial",
            1,
            "resources cleared after [\"dialog\", \"run\", \"answer\"]",
        ),
        (
            "client",
            1,
            "resources cleared after [\"run\", \"answer\", \"stop\"]",
        ),
    ] {
        test_process::run(CASE, mode, status, marker).await;
    }
}

fn worker_panic(fail_reporter: bool) {
    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Report,
        Dialog { locked: bool },
        Exit { code: i32, locked: bool },
    }

    let app = tauri::test::mock_app();
    let handle = app.handle().clone();
    let lock = Arc::new(parking_lot::Mutex::new(()));
    let (sent, received) = std::sync::mpsc::channel();
    chimera_panics::setup_panic_hook({
        let lock = lock.clone();
        move |_| {
            exit_after_panic(
                Some(&handle),
                crate::utils::main_thread::is_main_thread(),
                || {
                    let _ = sent.send(Event::Report);
                    anyhow::ensure!(!fail_reporter, "simulated reporter failure");
                    Ok(())
                },
                || {
                    let _ = sent.send(Event::Dialog {
                        locked: lock.try_lock().is_none(),
                    });
                },
                |_, code| {
                    let _ = sent.send(Event::Exit {
                        code,
                        locked: lock.try_lock().is_none(),
                    });
                },
            );
        }
    });
    let worker = std::thread::spawn({
        let lock = lock.clone();
        move || {
            let _held = lock.lock();
            panic!("simulated fatal worker");
        }
    });
    let outcome = worker.join();
    drop(std::panic::take_hook());
    assert!(outcome.is_err());
    assert_eq!(
        received.try_iter().collect::<Vec<_>>(),
        [
            Event::Report,
            Event::Exit {
                code: 1,
                locked: true
            }
        ]
    );
    assert!(lock.try_lock().is_some());
    println!("exit requested and worker unwound");
}

struct CleanupReceipt {
    events: Arc<Mutex<Vec<&'static str>>>,
    tasks: tokio_util::task::TaskTracker,
}

impl tauri::Resource for CleanupReceipt {}

impl Drop for CleanupReceipt {
    fn drop(&mut self) {
        if self.tasks.is_closed() && self.tasks.is_empty() {
            println!("resources cleared after {:?}", self.events.lock().unwrap());
        }
    }
}

fn main_thread_panic(composed: bool) {
    let app = tauri::test::mock_app();
    let handoff = Arc::new(MainThreadHandoff::default());
    let boundary = ExitBoundary::default();
    let signal = boundary.subscribe_shutdown();
    app.manage(boundary);
    app.manage(handoff.clone());
    let partial = StartupOwners::default();
    let (shutdown, tasks, events) = if composed {
        let (client, events) =
            tauri::async_runtime::block_on(crate::client::tests::recording_client(false));
        let shutdown = client.shutdown_child_token();
        let tasks = client.tasks().clone();
        app.manage(client);
        (shutdown, tasks, events)
    } else {
        (
            partial.shutdown.clone(),
            partial.tasks.clone(),
            Arc::default(),
        )
    };
    app.manage(partial);
    let executor: Arc<dyn MainThreadExecutor> =
        Arc::new(TauriMainThread::new(app.handle().clone(), handoff.clone()));
    let here = std::thread::current().id();
    let record = events.clone();
    tauri::async_runtime::spawn(tasks.track_future(async move {
        shutdown.cancelled().await;
        if !*signal.borrow() || !handoff.event_loop_lost().is_cancelled() {
            return;
        }
        let callback = record.clone();
        let reply = executor
            .run(move || {
                callback.lock().unwrap().push("run");
                std::thread::current().id()
            })
            .await;
        if matches!(reply, Ok(thread) if thread == here) {
            record.lock().unwrap().push("answer");
        }
    }));
    let fallback = events.clone();
    app.resources_table().add(CleanupReceipt { events, tasks });
    exit_after_panic(
        Some(app.handle()),
        true,
        || {
            anyhow::ensure!(composed, "simulated reporter failure");
            Ok(())
        },
        || fallback.lock().unwrap().push("dialog"),
        |_, _| unreachable!(),
    );
    panic!("main-thread cleanup returned without exiting");
}
