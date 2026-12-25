//! Vector verbs work on the column in place: the peak heap above the setup stays near the size
//! of the inputs and results, not a boxed value per element.

mod common;

use common::run;

const N: &str = "3000000";

/// Peak above setup stays under `budget_mb`, and the line gives `expected`.
fn bounded(setup: &[&str], last: &str, expected: &str, budget_mb: usize) {
    let (result, peak) = run(setup, last);
    assert_eq!(result.as_deref(), Ok(expected), "{last}");
    assert!(
        peak < budget_mb << 20,
        "{last}: peak {} MB over {budget_mb} MB",
        peak >> 20
    );
}

fn over_repeated(last: &str, expected: &str, budget_mb: usize) {
    let setup = format!("x:{N}#til 1000");
    bounded(&[&setup], last, expected, budget_mb);
}

#[test]
fn membership_does_not_box_each_element() {
    over_repeated("count x in x", N, 10);
}

#[test]
fn find_does_not_box_each_element() {
    over_repeated("count x?x", N, 40);
}

#[test]
fn distinct_does_not_box_each_element() {
    over_repeated("count distinct x", "1000", 10);
}

#[test]
fn fill_does_not_box_each_element() {
    over_repeated("count 0^x", N, 40);
}

#[test]
fn numeric_cast_does_not_box_each_element() {
    over_repeated("count `float$x", N, 40);
}

/// A contiguous range is copied once, with no index vector built to gather it.
#[test]
fn drop_remove_and_take_copy_the_range_directly() {
    over_repeated("count 1_x", "2999999", 36);
    over_repeated("count x _ 5", "2999999", 36);
    over_repeated("count 2900000#x", "2900000", 36);
    over_repeated("count -2900000#x", "2900000", 36);
}

/// The counts are validated and totalled where they lie, with no copy of them.
#[test]
fn where_expands_the_counts_without_copying_them() {
    bounded(&["x:3000000#1"], "count where x", N, 36);
}

/// An atom needle scans the column once and builds no table.
#[test]
fn atom_needle_scans_without_a_table() {
    bounded(&["x:til 3000000"], "x?2999999", "2999999", 1);
    bounded(&["x:til 3000000"], "x?-5", "3000000", 1);
    bounded(&["x:til 3000000"], "2999999 in x", "1b", 1);
    bounded(&["x:til 3000000"], "-5 in x", "0b", 1);
}
