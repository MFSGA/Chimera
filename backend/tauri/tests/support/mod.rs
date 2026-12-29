//! Parent-owned process and filesystem boundaries for desktop tests.

use std::{fs, process::Stdio, time::Duration};
use tokio::process::Command;

/// Always reap the child before removing its working directory. Both
/// process::exit and Tauri mock windows can outlive a child TempDir guard.
pub async fn run(
    mut command: Command,
    input: &[u8],
    timeout: Duration,
    expected_status: i32,
    marker: &str,
) -> String {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let source = root.join("input");
    let output = root.join("output");
    let spawn = || -> std::io::Result<_> {
        fs::write(&source, input)?;
        let log = fs::File::create(&output)?;
        command
            .current_dir(root)
            .env("HOME", root)
            .env("TMPDIR", root)
            .env("TEMP", root)
            .env("TMP", root)
            .stdin(Stdio::from(fs::File::open(source)?))
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .kill_on_drop(true);
        for prefix in ["CLASH_CHIMERA", "CLASH_CHIMERA_DEV", "CHIMERA_E2E"] {
            command
                .env(format!("{prefix}_CONFIG_DIR"), root.join("config"))
                .env(format!("{prefix}_DATA_DIR"), root.join("data"));
        }
        let child = command.spawn();
        drop(command);
        child
    };
    let mut child = match spawn() {
        Ok(child) => child,
        Err(error) => {
            panic!(
                "starting {marker} failed: {error}, cleanup {:?}",
                directory.close()
            )
        }
    };
    let result = tokio::time::timeout(timeout, child.wait()).await;
    let cleanup = if matches!(result, Ok(Ok(_))) {
        Ok(())
    } else {
        child.kill().await
    };
    drop(child);
    let diagnostic = fs::read_to_string(output);
    let config = root.join("config").try_exists();
    let data = root.join("data").try_exists();
    let removed = directory.close();
    assert!(
        matches!(&result, Ok(Ok(status)) if status.code() == Some(expected_status))
            && matches!(&diagnostic, Ok(text) if text.contains(marker))
            && matches!(config, Ok(false))
            && matches!(data, Ok(false))
            && cleanup.is_ok()
            && removed.is_ok(),
        "expected {expected_status} and {marker:?}, got {result:?} {diagnostic:?}, config {config:?}, data {data:?}, process cleanup {cleanup:?}, directory cleanup {removed:?}"
    );
    diagnostic.unwrap()
}
