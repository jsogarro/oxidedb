//! A result past a size cap is refused before it is built: the peak heap above the setup stays
//! small and the error is the one the cap always gave. The caps are O's own (`MAX_LOGICAL_ITEMS`
//! for general lists, `MAX_ELEMS` for vectors); the accepted-result rows below are q-verified.

mod heap_probe;

use heap_probe::run;
use oxidedb::QError;

const PEAK_BUDGET: usize = 64 * 1024 * 1024;

fn refused_under(setup: &[&str], last: &str, is_expected: fn(&QError) -> bool, budget: usize) {
    let (result, peak) = run(setup, last);
    let err = result.expect_err(last);
    assert!(is_expected(&err), "{last}: got {err:?}");
    assert!(peak < budget, "{last}: peak {} MB", peak >> 20);
}

fn refused_small(setup: &[&str], last: &str, is_expected: fn(&QError) -> bool) {
    refused_under(setup, last, is_expected, PEAK_BUDGET);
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
    refused_small(&["l:((1;`a);2)", "i:9000000#0 1"], "l[0;i]", is_limit);
    refused_small(&["l:(til 10;til 10)", "i:2000000#0"], "l[0 1;i]", is_limit);
}

/// Results that stay simple vectors have the element cap, not the list cap: the early check
/// must not refuse them. Counts verified in q 4.1.
fn built_with_count(setup: &[&str], expr: &str, count: &str) {
    let (result, _) = run(setup, expr);
    assert_eq!(result.as_deref(), Ok(count), "{expr}");
}

#[test]
fn a_join_that_stays_a_vector_is_still_built() {
    built_with_count(&[], "count (til 5000000),til 4000000", "9000000");
}

#[test]
fn an_index_that_stays_a_vector_is_still_built() {
    built_with_count(&["l:(1;`a)"], "count l 9000000#0", "9000000");
}

#[test]
fn string_of_a_vector_past_the_cap_is_refused_before_building() {
    // 1 MB budget: the in-loop check allocates tens of MB before stopping, so only the up-front
    // length check stays under it.
    refused_under(&["x:til 10000000"], "string x", is_limit, 1 << 20);
}

/// The strings of a vector are totalled as they are built, so the cap is hit after the first few
/// hundred thousand digits and not after all of them are allocated.
#[test]
fn string_of_a_vector_stops_at_the_cap_while_building() {
    refused_small(&[], "string til 999999", is_limit);
    refused_small(&[], "string 1e300*til 999999", is_limit);
}

/// Out-of-range positions share one null copy of the list's first item, so peak memory stays
/// near the in-range form instead of growing quadratically.
#[test]
fn out_of_range_list_index_shares_its_null() {
    let setup = ["f:((1999#1),`a;1)"];
    let (in_range, in_peak) = run(&setup, "count f[2000#0]");
    assert!(is_limit(&in_range.unwrap_err()));
    let (out_range, out_peak) = run(&setup, "count f[2000#5]");
    assert!(is_limit(&out_range.unwrap_err()));
    assert!(
        out_peak < in_peak + (2 << 20),
        "out-of-range peak {} KB exceeded in-range {} KB + 2 MB",
        out_peak >> 10,
        in_peak >> 10
    );
}

/// `string` on a general list shares the running logical-size total with vectors across nesting,
/// stopping as soon as the cap is passed instead of converting every item first.
#[test]
fn string_of_a_general_list_stops_at_the_cap_while_building() {
    refused_under(
        &["s:`$5000#\"x\"", "l:(2000#s),1"],
        "count string l",
        is_limit,
        16 << 20,
    );
    refused_under(
        &["s:`$5000#\"x\"", "v:150#s", "n:(v;v;v;v;v;v;v;v;v;v)"],
        "count string n",
        is_limit,
        16 << 20,
    );
}

/// A trailing empty index must not zero out the depth-index size pre-check for the prefix built
/// before it; a leading empty index returns empty without building anything.
#[test]
fn depth_index_with_trailing_empty_index_is_refused_before_building() {
    refused_under(
        &["m:((1 2;3 4);(5 6;7 8))"],
        "count m[3000#0;3000#0;0#0]",
        is_limit,
        16 << 20,
    );
    refused_under(
        &["m:((1 2;3 4);(5 6;7 8))", "i:900000#0"],
        "count m[i;i;0#0]",
        is_limit,
        16 << 20,
    );
    refused_under(
        &["m:((1 2;3 4);(5 6;7 8))", "i:900000#0"],
        "count m[i;i;()]",
        is_limit,
        16 << 20,
    );
}

#[test]
fn depth_index_with_leading_empty_index_returns_empty_without_building() {
    let (result, peak) = run(
        &["m:((1 2;3 4);(5 6;7 8))"],
        "m[0#0;900000#0;900000#0]~()",
    );
    assert_eq!(result.as_deref(), Ok("1b"));
    assert!(peak < (32 << 20), "0#0 peak {} MB", peak >> 20);

    let (result, peak) = run(
        &["m:((1 2;3 4);(5 6;7 8))"],
        "m[();900000#0;900000#0]~()",
    );
    assert_eq!(result.as_deref(), Ok("1b"));
    assert!(peak < (32 << 20), "() peak {} MB", peak >> 20);
}
