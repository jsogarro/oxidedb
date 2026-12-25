//! A counting allocator and a runner that reports the peak heap a line held above its setup.

use oxidedb::{Interpreter, QError};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

/// Counts live bytes and the high-water mark of them.
struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is forwarded unchanged to `System`; the counters only observe sizes.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc(layout);
        if !p.is_null() {
            PEAK.fetch_max(
                LIVE.fetch_add(layout.size(), Relaxed) + layout.size(),
                Relaxed,
            );
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let p = System.realloc(ptr, layout, new_size);
        if !p.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            PEAK.fetch_max(LIVE.fetch_add(new_size, Relaxed) + new_size, Relaxed);
        }
        p
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// One test at a time: the counters are process-wide.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Runs `setup` then `last` on a 64 MB thread; the last line's result (displayed only when
/// small) and the bytes the last line held at its high point beyond what setup left live.
pub fn run(setup: &[&str], last: &str) -> (Result<String, QError>, usize) {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let setup: Vec<String> = setup.iter().map(|s| s.to_string()).collect();
    let last = last.to_string();
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let mut i = Interpreter::new();
            for l in &setup {
                i.eval_line(l).unwrap();
            }
            let base = LIVE.load(Relaxed);
            PEAK.store(base, Relaxed);
            let result = i.eval_line(&last).map(|v| match v {
                Some(v) if v.logical_size() < 100 => v.to_string(),
                _ => String::new(),
            });
            (result, PEAK.load(Relaxed).saturating_sub(base))
        })
        .unwrap()
        .join()
        .expect("thread panicked")
}
