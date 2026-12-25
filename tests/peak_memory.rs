//! Vector verbs work on the column in place: the peak heap above the setup stays near the size
//! of the inputs and results, not a boxed value per element.

mod heap_probe;

use heap_probe::run;

const N: &str = "3000000";

/// A column of `N` longs: 8 bytes each.
const COLUMN_MB: usize = 24;
/// The `N` booleans a membership or comparison returns: one byte each.
const BOOLS_MB: usize = 3;
/// Slack over a result column for a lookup, fill or cast: the 1000-key table and the allocator.
const RESULT_HEADROOM_MB: usize = 16;
/// Slack over the one copied column of a drop, take or `where`.
const COPY_HEADROOM_MB: usize = 12;
/// Slack over the booleans of a membership.
const BOOLS_HEADROOM_MB: usize = 7;

/// The heap `last` holds above `setup` stays under `budget_mb`, and the line gives `expected`.
fn peak_under(setup: &[&str], last: &str, expected: &str, budget_mb: usize) {
    let (result, peak) = run(setup, last);
    assert_eq!(result.as_deref(), Ok(expected), "{last}");
    assert!(
        peak < budget_mb << 20,
        "{last}: peak {} MB over {budget_mb} MB",
        peak >> 20
    );
}

/// `peak_under` with `x` set to `N` longs drawn from 1000 distinct values.
fn peak_over_repeated_column(last: &str, expected: &str, budget_mb: usize) {
    let setup = format!("x:{N}#til 1000");
    peak_under(&[&setup], last, expected, budget_mb);
}

#[test]
fn membership_does_not_box_each_element() {
    peak_over_repeated_column("count x in x", N, BOOLS_MB + BOOLS_HEADROOM_MB);
}

#[test]
fn find_does_not_box_each_element() {
    peak_over_repeated_column("count x?x", N, COLUMN_MB + RESULT_HEADROOM_MB);
}

#[test]
fn distinct_does_not_box_each_element() {
    peak_over_repeated_column("count distinct x", "1000", 10);
}

#[test]
fn union_does_not_build_the_joined_copy() {
    peak_over_repeated_column("count x union x", "1000", 10);
}

#[test]
fn fill_does_not_box_each_element() {
    peak_over_repeated_column("count 0^x", N, COLUMN_MB + RESULT_HEADROOM_MB);
}

#[test]
fn numeric_cast_does_not_box_each_element() {
    peak_over_repeated_column("count `float$x", N, COLUMN_MB + RESULT_HEADROOM_MB);
}

/// A contiguous range is copied once, with no index vector built to gather it.
#[test]
fn drop_copies_the_range_directly() {
    peak_over_repeated_column("count 1_x", "2999999", COLUMN_MB + COPY_HEADROOM_MB);
}

#[test]
fn remove_copies_the_range_directly() {
    peak_over_repeated_column("count x _ 5", "2999999", COLUMN_MB + COPY_HEADROOM_MB);
}

#[test]
fn take_from_the_front_copies_the_range_directly() {
    peak_over_repeated_column("count 2900000#x", "2900000", COLUMN_MB + COPY_HEADROOM_MB);
}

#[test]
fn take_from_the_back_copies_the_range_directly() {
    peak_over_repeated_column("count -2900000#x", "2900000", COLUMN_MB + COPY_HEADROOM_MB);
}

/// The counts are validated and totalled where they lie, with no copy of them.
#[test]
fn where_expands_the_counts_without_copying_them() {
    peak_under(
        &["x:3000000#1"],
        "count where x",
        N,
        COLUMN_MB + COPY_HEADROOM_MB,
    );
}

/// An atom needle scans the column once and builds no table.
#[test]
fn atom_needle_scans_without_a_table() {
    peak_under(&["x:til 3000000"], "x?2999999", "2999999", 1);
    peak_under(&["x:til 3000000"], "x?-5", "3000000", 1);
    peak_under(&["x:til 3000000"], "2999999 in x", "1b", 1);
    peak_under(&["x:til 3000000"], "-5 in x", "0b", 1);
}

/// Tables sized to the distinct keys: `x` is `til 3000000`, every key distinct, so a table that
/// regrows from empty holds its old and new bucket arrays together at its last doubling.
/// A column is 24 MB. A `u64` set takes 2^22 buckets of 9 bytes, 38 MB; a key-to-index map
/// takes 2^22 buckets of 17 bytes, 71 MB.
fn all_distinct(last: &str, expected: &str, budget_mb: usize) {
    peak_under(&["x:til 3000000"], last, expected, budget_mb);
}

#[test]
fn find_table_is_sized_up_front_for_distinct_keys() {
    // map 71 + result 24
    all_distinct("count x?x", N, 99);
}

#[test]
fn membership_table_is_sized_up_front_for_distinct_keys() {
    // set 38 + 3 MB of booleans
    all_distinct("count x in x", N, 42);
}

#[test]
fn distinct_table_is_sized_up_front_for_distinct_keys() {
    // set 38 + result 24
    all_distinct("count distinct x", N, 63);
}

#[test]
fn except_table_is_sized_up_front_for_distinct_keys() {
    // set 38 + 3 MB of booleans + the 24 MB of kept positions
    all_distinct("count x except x", "0", 70);
}

/// A vector against a general list is looked up an item at a time, never boxed whole.
/// `x` is a 24 MB column; the booleans of `in` take 3 MB, the longs of `?` 24 MB.
#[test]
fn a_general_list_operand_does_not_box_the_vector_operand() {
    peak_under(&["x:til 3000000"], "count x in (1;`a)", N, 5);
    peak_under(&["x:til 3000000"], "count (1;`a)?x", N, 30);
}

/// The kept positions are gathered as they are found: the booleans of the membership (3 MB) and
/// the result, with no second copy of the positions.
#[test]
fn except_and_inter_gather_the_kept_positions_once() {
    // the 24 MB of kept positions and the 24 MB of kept longs; the booleans are gone by then
    peak_under(&["x:til 3000000"], "count x except 5 6", "2999998", 52);
    peak_under(&["x:til 3000000"], "count x inter 5 6", "2", 5);
    peak_under(&["x:til 3000000"], "count x except (1;`a)", "2999999", 52);
}

/// `|`, `&`, `div`, `mod` and `within` collect the typed result directly, not a 16-byte item per
/// element first: the 24 MB longs (or 3 MB booleans) and nothing else.
#[test]
fn minmax_and_integer_division_collect_the_typed_column() {
    peak_under(&["x:til 3000000"], "count x|x", N, 28);
    peak_under(&["x:til 3000000"], "count x&x", N, 28);
    peak_under(&["x:til 3000000"], "count x div 7", N, 28);
    peak_under(&["x:til 3000000"], "count x mod 7", N, 28);
    peak_under(&["x:til 3000000"], "count x within 5 9", N, 12);
}

/// Taking past the end builds the cycle directly: the 24 MB result and no index vector.
#[test]
fn take_past_the_end_builds_the_cycle_without_an_index() {
    peak_under(&[], "count 3000000#7", N, 26);
    peak_under(&[], "count 3000000#1 2 3", N, 26);
    peak_under(&[], "count -3000000#1 2 3", N, 26);
    peak_under(&[], "count 3000000#0#0", N, 26);
}

/// An amend reads its index and its source in place: the checked positions (24 MB) and nothing
/// else for 3,000,000 of them.
#[test]
fn amend_borrows_the_index_and_the_source() {
    peak_under(
        &["x:til 3000000", "i:til 3000000", "y:til 3000000"],
        "x[i]:y",
        "",
        26,
    );
}

/// A scalar amend of a general list builds no table of the positions it writes (a general list
/// holds at most 1,000,000 items). 900,000 positions are 7 MB; the amended list is copied while
/// `l` still holds it (22 MB), after the size check, so a table of the positions built in the
/// check (18 MB) peaks at 33 MB against the 30 MB of the copy.
#[test]
fn scalar_list_amend_builds_no_position_table() {
    peak_under(&["l:(`a),til 899999", "i:til 900000"], "l[i]:7", "", 32);
}

/// A cast to the column's own type shares the column instead of copying it.
#[test]
fn identity_cast_shares_the_column() {
    peak_under(&["x:til 3000000"], "y:`long$x", "", 1);
    peak_under(&["x:`float$til 3000000"], "y:`float$x", "", 1);
    peak_under(&["x:3000000#1b"], "y:`boolean$x", "", 1);
}

/// `asc` and `desc` sort a copy of a typed column directly, without a position vector living
/// beside the gathered result (24 MB copy + sort scratch, not 24 MB positions + 24 MB result).
#[test]
fn asc_and_desc_sort_typed_column_without_a_position_vector() {
    let setup = "x:(2654435761*til 3000000) mod 3000000";
    peak_under(&[setup], "count asc x", N, 42);
    peak_under(&[setup], "count desc x", N, 42);
}

/// Fewer needles than haystack keys the table by the needles and scans the haystack once,
/// without building a table over the 3,000,000-item haystack.
#[test]
fn few_needles_key_table_by_needles_not_haystack() {
    peak_under(&["x:til 3000000"], "5 6 7 in x", "111b", 1);
    peak_under(&["x:til 3000000"], "-5 -6 -7 in x", "000b", 1);
    peak_under(&["x:til 3000000"], "x?5 6 7", "5 6 7", 1);
    peak_under(&["x:til 3000000"], "x?-5 -6 -7", "3000000 3000000 3000000", 1);
    peak_under(&["x:til 3000000"], "count (1 2 3) except x", "0", 1);
    peak_under(&["x:til 3000000"], "(-1 -2 -3) except x", "-1 -2 -3", 1);
    peak_under(&["x:til 3000000"], "(1 2 3) inter x", "1 2 3", 1);
    peak_under(&["x:til 3000000"], "count (-1 -2 -3) inter x", "0", 1);
}

/// `except` and `inter` filter a typed column directly by the membership mask (3 MB booleans +
/// 24 MB result), without an intermediate `Vec<usize>` of kept positions (which added 24 MB).
#[test]
fn except_and_inter_filter_typed_column_without_positions() {
    peak_under(&["x:til 3000000"], "count x except 5", "2999999", 32);
    peak_under(&["x:til 3000000"], "count x except 5 6", "2999998", 32);
    peak_under(&["x:til 3000000"], "count x except (1;`a)", "2999999", 32);
    peak_under(
        &["x:3000000#1"],
        "count x inter 1",
        N,
        32,
    );
}

/// `distinct` and `select` read a general list in place rather than cloning the list into a
/// temporary `Vec<Value>` before hashing or selecting.
#[test]
fn general_list_distinct_and_select_read_in_place() {
    let setup = "l:(`a),til 899999";
    peak_under(&[setup], "count distinct l", "900000", 60);
    peak_under(&[setup], "count l except (5;`z)", "899999", 55);
}
