#![cfg(feature = "redb-store")]
//! This test owns the process panic hook. Keep it in its own test binary.

mod support;

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use chimera_jobs::*;
use support::{capture, drain, service, settled};

#[tokio::test]
async fn a_blocking_handler_panic_is_a_durable_failure_without_fatal_cleanup() {
    let fatal = Arc::new(AtomicUsize::new(0));
    chimera_panics::setup_panic_hook({
        let fatal = fatal.clone();
        move |report| {
            fatal.fetch_add(1, Ordering::SeqCst);
            eprintln!("unexpected fatal callback: {:?}", report.payload);
        }
    });
    let (directory, mut jobs, _) = service(Limits::default(), capture()).await;
    // Keep the owner outside the fallible exercise. Even an assertion panic
    // must leave us able to join the journal and report cleanup failures.
    let result = tokio::spawn(exercise(jobs.client())).await;
    let stopped = tokio::spawn(async move { drain(&mut jobs).await }).await;
    let persisted = match (&result, &stopped) {
        (Ok((id, _)), Ok(())) => RedbJobStore::open(directory.path().join("jobs.redb"))
            .and_then(|mut journal| journal.get(*id))
            .map(|record| record.and_then(|run| run.completion().cloned())),
        _ => Ok(None),
    };
    let removed = directory.close();
    assert!(
        result.is_ok() && stopped.is_ok() && removed.is_ok(),
        "exercise {result:?}, shutdown {stopped:?}, directory cleanup {removed:?}"
    );
    let (_, expected) = result.unwrap();
    assert_eq!(persisted.unwrap(), Some(expected));
    assert_eq!(
        fatal.load(Ordering::SeqCst),
        0,
        "the blocking task requested process shutdown"
    );
}

async fn exercise(client: JobsClient) -> (RunId, Completion) {
    let calls = Arc::new(AtomicUsize::new(0));
    let job = Job::blocking(JobDefinition::manual("blocking-panic"), (), {
        let calls = calls.clone();
        move |_, ()| {
            if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                panic!("synthetic failure in a blocking handler");
            }
            Ok(42_u32)
        }
    })
    .unwrap();
    client.reconcile("default", 1, vec![job]).await.unwrap();
    let failed = client.run_now("blocking-panic").await.unwrap();
    let completion = tokio::time::timeout(Duration::from_secs(5), failed.wait())
        .await
        .expect("blocking failure must settle")
        .unwrap();
    let expected = Completion {
        outcome: Outcome::Failed(JobError::new("panicked", "Blocking handler panicked")),
        output: Output::None,
        journal: JournalState::Durable,
    };
    assert_eq!(completion, expected);
    settled(&client).await;
    let retry = client.run_now("blocking-panic").await.unwrap();
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), retry.wait_output::<u32>())
            .await
            .expect("retry must finish")
            .unwrap(),
        42
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    settled(&client).await;
    (failed.id, expected)
}
