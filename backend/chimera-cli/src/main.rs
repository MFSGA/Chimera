#[tokio::main]
async fn main() -> std::process::ExitCode {
    chimera_cli::run_process().await
}
