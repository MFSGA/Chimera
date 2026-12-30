#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "script-javascript")]
mod script_heap;
#[cfg(all(feature = "script-javascript", not(feature = "dhat-heap")))]
#[global_allocator]
static ALLOC: script_heap::ScriptHeap<std::alloc::System> =
    script_heap::ScriptHeap(std::alloc::System);
#[cfg(all(feature = "script-javascript", feature = "dhat-heap"))]
#[global_allocator]
static ALLOC: script_heap::ScriptHeap<dhat::Alloc> = script_heap::ScriptHeap(dhat::Alloc);
#[cfg(all(not(feature = "script-javascript"), feature = "dhat-heap"))]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn main() -> std::process::ExitCode {
    #[cfg(all(feature = "script-javascript", desktop))]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--internal-js-sandbox"))
    {
        script_heap::enable();
        return chimera_lib::run_script_child();
    }
    // WebKitGTK 2.54.1 can trap in Skia's GrResourceCache on Linux.
    // Keep the workaround local to desktop dev builds and respect an explicit override.
    #[cfg(all(target_os = "linux", dev, debug_assertions, not(feature = "e2e")))]
    if std::env::var_os("WEBKIT_SKIA_ENABLE_CPU_RENDERING").is_none() {
        // SAFETY: This is the first operation in main, before spawning any threads
        // or initializing GTK, WebKit, or the async runtime.
        unsafe { std::env::set_var("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1") };
    }

    chimera_lib::run()
}
