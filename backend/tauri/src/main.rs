#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn main() -> std::process::ExitCode {
    // WebKitGTK 2.54.1 can trap in Skia's GrResourceCache on Linux.
    // Keep the workaround local to desktop dev builds and respect an explicit override.
    #[cfg(all(target_os = "linux", dev, debug_assertions, not(feature = "e2e")))]
    if std::env::var_os("WEBKIT_SKIA_ENABLE_CPU_RENDERING").is_none() {
        // SAFETY: This is the first operation in main, before spawning any threads
        // or initializing GTK, WebKit, or the async runtime.
        unsafe { std::env::set_var("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1") };
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(result) = chimera_lib::widget::maybe_run_from_command_line() {
        return result;
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(result) = chimera_lib::panic_reporter::maybe_run_from_command_line() {
        return result;
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(result) = chimera_lib::startup_reporter::maybe_run_from_command_line() {
        return result;
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(result) = chimera_lib::migration_child::maybe_run_from_command_line() {
        return result;
    }

    #[cfg(windows)]
    if let Some(result) = chimera_utils::process::windows_shutdown_helper_entry() {
        if let Err(error) = result {
            eprintln!("Windows core shutdown helper failed: {error}");
            return std::process::ExitCode::FAILURE;
        }
        return std::process::ExitCode::SUCCESS;
    }

    chimera_lib::run()
}
