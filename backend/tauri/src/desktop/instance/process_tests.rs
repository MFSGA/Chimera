//! A real process owns a private test endpoint while the parent launches again.
//! No Tauri app, user directories, system proxy or elevated process is involved.

use std::{env, path::Path, process::Stdio, time::Duration};

use anyhow::{Context as _, Result, bail, ensure};
use chimera_single_instance::{
    endpoint::Namespace,
    instance::{Launch, Primary},
};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    process::{Child, Command},
    time::timeout,
};

use super::{Acquired, HandOffError, acquire, acquire_with, wait_for_release};

const TEST: Namespace = Namespace::new("chimera-inst-process-test");
const OWNER_ROOT: &str = "CHIMERA_TEST_INSTANCE_OWNER_ROOT";
const TEST_NAME: &str = "desktop::instance::process_tests::handoff_then_replace_exiting_process";
const LIMIT: Duration = Duration::from_secs(15);

fn ordinary_launch() -> Launch {
    Launch {
        args: vec![
            "chimera".into(),
            "chimera://install-config?fixture=one".into(),
        ],
        cwd: None,
        elevated: false,
    }
}

// Pipe bytes synchronize the test only. The launch and the shutdown replies
// must both cross the production instance endpoint.
async fn run_owner(root: &Path) -> Result<()> {
    let Acquired::Primary(mut launches) = acquire(TEST, root).await? else {
        bail!("child did not become the first owner");
    };
    launches.allow_yield();
    let boundary = crate::utils::exit::ExitBoundary::with_primary(launches.primary());
    let _shutdown = boundary.subscribe_shutdown();
    let mut output = tokio::io::stderr();
    output.write_all(b"R").await?;
    output.flush().await?;
    let received = launches.recv().await.context("launch queue closed")?;
    ensure!(!received.yielding && received.launch == ordinary_launch());
    // The app's listener task has not been scheduled yet. A peer must still
    // see shutdown as soon as the synchronous exit boundary returns.
    boundary.notify_shutdown();
    output.write_all(b"S").await?;
    output.flush().await?;
    let mut input = tokio::io::stdin();
    tokio::select! {
        biased;
        unexpected = launches.recv() => bail!("extra launch or lost endpoint: {unexpected:?}"),
        signal = input.read_u8() => ensure!(signal? == b'X'),
    }
    Ok(())
}

async fn exercise_handoff(child: &mut Child, root: &Path) -> Result<()> {
    let pid = child.id().context("owner has already exited")?;
    let events = child.stderr.as_mut().context("missing owner event pipe")?;
    ensure!(events.read_u8().await? == b'R', "owner failed to start");
    let handoff = acquire_with(TEST, root, ordinary_launch(), LIMIT, LIMIT).await?;
    ensure!(matches!(handoff, Acquired::HandedOff), "{handoff:?}");
    ensure!(
        events.read_u8().await? == b'S',
        "owner did not receive the URL"
    );

    // A restart must not be acknowledged as delivered to a draining process.
    // Zero budget still observes a second shutdown acknowledgement from the same PID.
    let retry = acquire_with(TEST, root, ordinary_launch(), LIMIT, Duration::ZERO).await;
    ensure!(
        matches!(&retry, Err(HandOffError::NotReleased { primary_pid, .. }) if *primary_pid == pid),
        "expected a shutdown reply from PID {pid}, got {retry:?}"
    );
    ensure!(
        wait_for_release(TEST, root, Some(Duration::ZERO))
            .await?
            .is_none()
    );
    let release = child.stdin.as_mut().context("missing release pipe")?;
    release.write_u8(b'X').await?;
    release.flush().await?;
    // Match the restart bridge. It claims the released endpoint transiently,
    // then drops that claim before the next desktop process acquires it.
    let released = wait_for_release(TEST, root, Some(Duration::from_secs(5)))
        .await?
        .context("owner failed to release its endpoint")?;
    drop(released);
    let next = acquire(TEST, root).await?;
    ensure!(
        matches!(next, Acquired::Primary(_)),
        "did not take over: {next:?}"
    );
    Ok(())
}

#[tokio::test]
async fn handoff_then_replace_exiting_process() -> Result<()> {
    if let Some(root) = env::var_os(OWNER_ROOT) {
        return timeout(LIMIT, run_owner(Path::new(&root))).await?;
    }
    let root = tempfile::tempdir()?;
    let mut child = Command::new(env::current_exe()?)
        .args(["--exact", TEST_NAME, "--nocapture"])
        .env(OWNER_ROOT, root.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let outcome = timeout(LIMIT, exercise_handoff(&mut child, root.path()))
        .await
        .context("instance handoff timed out")
        .and_then(std::convert::identity);
    // Closing stdin also releases the fixture if the parent assertion failed.
    drop(child.stdin.take());
    let status = timeout(LIMIT, child.wait_with_output()).await;
    let output = match status {
        Ok(Ok(output)) => output,
        failure => bail!("owner cleanup failed: {failure:?}, handoff: {outcome:?}"),
    };
    ensure!(
        output.status.success(),
        "owner exited with {}, handoff: {outcome:?}, {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    outcome
}

async fn claim_now(root: &tempfile::TempDir) -> Result<Option<Primary>> {
    Ok(timeout(
        LIMIT,
        wait_for_release(TEST, root.path(), Some(Duration::ZERO)),
    )
    .await??)
}

#[tokio::test]
async fn zero_budget_checks_only_the_requested_root_and_can_reclaim_it() -> Result<()> {
    let first = tempfile::tempdir()?;
    let other = tempfile::tempdir()?;
    let owner = claim_now(&first).await?.context("first instance")?;
    let _independent = claim_now(&other).await?.context("independent instance")?;
    ensure!(claim_now(&first).await?.is_none());
    drop(owner);
    ensure!(claim_now(&first).await?.is_some());
    ensure!(claim_now(&other).await?.is_none());
    Ok(())
}
