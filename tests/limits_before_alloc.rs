//! A result past a size cap is refused before it is built: the peak heap above the setup stays
//! small and the error is the one the cap always gave. The caps are O's own (`MAX_LOGICAL_ITEMS`
//! for general lists, `MAX_ELEMS` for vectors); the accepted-result rows below are q-verified.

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

const PEAK_BUDGET: usize = 64 * 1024 * 1024;

/// Runs `setup` then `last` on a 64 MB thread; the last line's result (displayed only when
/// small) and the bytes the last line held at its high point beyond what setup left live.
fn run(setup: &[&str], last: &str) -> (Result<String, QError>, usize) {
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

fn refused_small(setup: &[&str], last: &str, is_expected: fn(&QError) -> bool) {
    let (result, peak) = run(setup, last);
    let err = result.expect_err(last);
    assert!(is_expected(&err), "{last}: got {err:?}");
    assert!(peak < PEAK_BUDGET, "{last}: peak {} MB", peak >> 20);
}

fn is_limit(e: &QError) -> bool {
    matches!(e, QError::Limit(_))
}

fn is_length(e: &QError) -> bool {
    matches!(e, QError::Length)
}

#[test]
fn join_into_a_list_past_the_cap_is_refused_before_building() {
    refused_small(&["x:til 9999999"], "x,`a", is_limit);
}

#[test]
fn union_is_refused_before_building() {
    refused_small(&["x:til 9999999"], "union[x;`a]", is_limit);
}

#[test]
fn take_into_a_list_past_the_cap_is_refused_before_building() {
    refused_small(&["l:1,`a"], "10000000#l", is_limit);
}

#[test]
fn take_of_the_empty_list_past_the_cap_is_refused_before_building() {
    refused_small(&[], "9000000#()", is_limit);
}

#[test]
fn atomic_length_mismatch_is_found_before_splitting_the_vector() {
    refused_small(&["l:1,`a", "x:til 10000000"], "l+x", is_length);
    refused_small(&["l:1,`a", "x:til 10000000"], "x+l", is_length);
}

#[test]
fn cut_into_pieces_past_the_cap_is_refused_before_building() {
    refused_small(&["x:til 2000000"], "x _ x", is_limit);
}

#[test]
fn indexing_a_list_into_a_list_past_the_cap_is_refused_before_building() {
    refused_small(&["l:1,`a", "i:9000000#0 1"], "l i", is_limit);
    refused_small(&["l:1,`a", "i:9000000#0 1"], "l@i", is_limit);
}

/// Results that stay simple vectors have the element cap, not the list cap: the early check
/// must not refuse them. Counts verified in q 4.1.
#[test]
fn results_that_stay_vectors_are_still_built() {
    for (setup, expr, count) in [
        (&[][..], "count (til 5000000),til 4000000", "9000000"),
        (&["l:(1;`a)"][..], "count l 9000000#0", "9000000"),
    ] {
        let (result, _) = run(setup, expr);
        assert_eq!(result.as_deref(), Ok(count), "{expr}");
    }
}

#[test]
fn string_of_a_vector_past_the_cap_is_refused_before_building() {
    refused_small(&["x:til 10000000"], "string x", is_limit);
}
