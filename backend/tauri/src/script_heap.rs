//! Heap accounting is enabled only in the one-shot Boa child, before reading
//! stdin. The desktop process delegates directly to the original allocator.
use std::{
    alloc::{GlobalAlloc, Layout},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

pub struct ScriptHeap<A>(pub A);
const DISABLED: usize = usize::MAX;
const LIMIT: usize = 32 * 1024 * 1024;
static REMAINING: AtomicUsize = AtomicUsize::new(DISABLED);

pub fn enable() {
    REMAINING.store(LIMIT, Relaxed);
}

fn reserve(size: usize) {
    if REMAINING.load(Relaxed) != DISABLED
        && REMAINING
            .try_update(Relaxed, Relaxed, |n| n.checked_sub(size))
            .is_err()
    {
        // Allocator failure must not unwind, format a message or run destructors.
        #[cfg(unix)]
        unsafe {
            unsafe extern "C" {
                fn _exit(status: i32) -> !;
            }
            _exit(86);
        }
        #[cfg(windows)]
        unsafe {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn ExitProcess(code: u32) -> !;
            }
            ExitProcess(86);
        }
        #[cfg(not(any(unix, windows)))]
        std::process::abort();
    }
}

fn release(size: usize) {
    if REMAINING.load(Relaxed) != DISABLED {
        let _ = REMAINING.try_update(Relaxed, Relaxed, |n| {
            Some(n.saturating_add(size).min(LIMIT))
        });
    }
}

// SAFETY: exact layout, alignment and pointer are passed unchanged to the
// configured allocator. Failed reallocations leave the old block charged.
unsafe impl<A: GlobalAlloc> GlobalAlloc for ScriptHeap<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        reserve(layout.size());
        let p = unsafe { self.0.alloc(layout) };
        if p.is_null() {
            release(layout.size())
        }
        p
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        reserve(layout.size());
        let p = unsafe { self.0.alloc_zeroed(layout) };
        if p.is_null() {
            release(layout.size())
        }
        p
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { self.0.dealloc(ptr, layout) };
        release(layout.size())
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let growth = size.saturating_sub(layout.size());
        reserve(growth);
        let p = unsafe { self.0.realloc(ptr, layout, size) };
        release(if p.is_null() {
            growth
        } else {
            layout.size().saturating_sub(size)
        });
        p
    }
}
