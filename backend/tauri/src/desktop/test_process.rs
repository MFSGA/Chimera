//! Run global process hooks and Tauri mock windows outside the shared test binary.

#[path = "../../tests/support/mod.rs"]
mod support;

const CHILD: &str = "CHIMERA_TEST_DESKTOP_CHILD";

pub(crate) fn mode(case: &str) -> Option<String> {
    let mode = std::env::var(CHILD).ok()?;
    assert!(
        std::env::args()
            .skip(1)
            .eq(["--exact", case, "--nocapture"])
    );
    assert_eq!(
        std::env::temp_dir().canonicalize().unwrap(),
        std::env::current_dir().unwrap().canonicalize().unwrap(),
        "all fixture files must stay under the parent-owned root",
    );
    Some(mode)
}

pub(crate) async fn run(case: &str, mode: &str, status: i32, marker: &str) {
    let mut command = tokio::process::Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", case, "--nocapture"])
        .env(CHILD, mode);
    // The child changes its working directory. Keep a caller-supplied
    // WebUI fixture relative to the directory where the test was started.
    if mode == "rpc-webui" {
        if let Some(dist) = std::env::var_os("CHIMERA_HTTP_UI_DIST") {
            command.env("CHIMERA_HTTP_UI_DIST", std::path::absolute(dist).unwrap());
        }
    }
    support::run(
        command,
        &[],
        std::time::Duration::from_secs(15),
        status,
        marker,
    )
    .await;
}
