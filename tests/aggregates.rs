//! `sum prd min max avg`. Every expected result is a row of the verification comment on
//! issue #110 or was run in q 4.1; where O differs from q on purpose the test says so.

use oxidedb::{Interpreter, Value};

fn run(src: &str) -> String {
    match Interpreter::new().eval_line(src) {
        Ok(Some(v)) => v.to_string(),
        Ok(None) => String::new(),
        Err(e) => e.to_string(),
    }
}

fn check(rows: &[(&str, &str)]) {
    for (src, want) in rows {
        assert_eq!(run(src), *want, "{src}");
    }
}

/// q returns an empty general list `()` for these.
fn is_empty_list(src: &str) -> bool {
    matches!(
        Interpreter::new().eval_line(src),
        Ok(Some(Value::List(items))) if items.is_empty()
    )
}

#[test]
fn sum_over_vectors_and_atoms() {
    check(&[
        ("sum 1 2 3", "6"),
        ("sum 1 2.5", "3.5"),
        ("sum 1 2 3f", "6f"),
        ("sum 1 0N 3", "4"),
        ("sum 0#0", "0"),
        ("sum 0#0f", "0f"),
        ("sum 0n 1.5", "1.5"),
        ("sum 0n 0n", "0f"),
        ("sum 5", "5"),
        ("sum 0N", "0N"),
        ("sum 0n", "0n"),
        ("sum 9223372036854775806 1", "0W"),
    ]);
}

#[test]
fn sum_of_booleans_is_a_long() {
    // Deviation: q gives 2i for `sum 101b` and 1b for `sum 1b`; O promotes booleans to long.
    check(&[("sum 101b", "2"), ("sum 1b", "1")]);
}

#[test]
fn sum_adds_the_items_of_a_general_list() {
    check(&[
        ("sum (1 2;3 4)", "4 6"),
        ("sum (1 2;3 4;5 6)", "9 12"),
        ("sum (1 2;3)", "4 5"),
        ("sum (1;2.5)", "3.5"),
        // item-wise `+`, so a null item is not skipped
        ("sum (1 0N;3 4)", "4 0N"),
        ("sum (1 2;3 4 5)", "'length"),
        ("sum enlist 101b", "101b"),
        ("sum (1;`a)", "'type"),
        ("sum (1 2;\"ab\")", "'type"),
    ]);
    assert!(is_empty_list("sum ()"));
}

#[test]
fn sum_rejects_characters_and_symbols() {
    // Deviation: q sums characters by code (`sum "ab"` is 195i) and returns a character or
    // symbol atom unchanged; O treats characters and symbols as non-numbers.
    check(&[
        ("sum `a`b", "'type"),
        ("sum \"ab\"", "'type"),
        ("sum \"a\"", "'type"),
        ("sum `a", "'type"),
    ]);
}

#[test]
fn sum_and_prd_overflow_is_an_error() {
    // Deviation: q wraps (`sum 9223372036854775806 1 1` is 0N, `prd 9223372036854775806 2` is
    // -4); O reports 'overflow, as `+` and `*` do.
    check(&[
        ("sum 9223372036854775806 1 1", "'overflow"),
        ("sum -9223372036854775806 -2", "'overflow"),
        ("prd 9223372036854775806 2", "'overflow"),
    ]);
}

#[test]
fn prd_over_vectors_and_atoms() {
    check(&[
        ("prd 1 2 3 4", "24"),
        ("prd 0#0", "1"),
        ("prd 0#0f", "1f"),
        ("prd 1 0N 3", "3"),
        ("prd 2 0N", "2"),
        ("prd 0N 0N", "1"),
        ("prd 1 2.5", "2.5"),
        ("prd 0n 2f", "2f"),
        ("prd 0n 0n", "1f"),
        ("prd 101b", "0"),
        ("prd \"ab\"", "'type"),
        ("prd (1 2;3 4)", "3 8"),
        ("prd (1 0N;3 4)", "3 0N"),
        ("prd (1;2.5)", "2.5"),
    ]);
    assert!(is_empty_list("prd ()"));
}

#[test]
fn max_and_min_over_vectors_and_atoms() {
    check(&[
        ("max 3 1 2", "3"),
        ("min 3 1 2", "1"),
        ("max 0N 1", "1"),
        ("min 0N 1", "1"),
        ("max 0N 3", "3"),
        ("min 0N 3", "3"),
        ("max 1 0N 3", "3"),
        ("max 1 9223372036854775807", "0W"),
        ("max 1 0N 9223372036854775807", "0W"),
        ("min -9223372036854775807 5", "-0W"),
        ("max 1 2.5", "2.5"),
        ("max 0n 1 2f", "2f"),
        ("min 0n 3 1f", "1f"),
        ("max 5", "5"),
        ("max 2.5", "2.5"),
        ("max 0N", "0N"),
        ("max `a", "`a"),
        ("max \"a\"", "\"a\""),
    ]);
}

#[test]
fn max_and_min_of_nothing_are_the_infinities() {
    check(&[
        ("max 0#0", "-0W"),
        ("min 0#0", "0W"),
        ("max 0N 0N", "-0W"),
        ("min 0N 0N", "0W"),
        ("max 0#0f", "-0w"),
        ("min 0#0f", "0w"),
        ("max 0n 0n", "-0w"),
        ("min 0n 0n", "0w"),
    ]);
    assert!(is_empty_list("max ()"));
    assert!(is_empty_list("min ()"));
}

#[test]
fn max_and_min_of_booleans_stay_boolean() {
    check(&[
        ("max 101b", "1b"),
        ("min 101b", "0b"),
        ("max 1b", "1b"),
        ("max 0#0b", "0b"),
        ("min 0#0b", "1b"),
    ]);
}

#[test]
fn max_and_min_compare_characters() {
    check(&[
        ("max \"abc\"", "\"c\""),
        ("max \"ab\"", "\"b\""),
        ("min \"ab\"", "\"a\""),
        ("max \"a b\"", "\"b\""),
        ("min \"a b\"", "\" \""),
    ]);
}

#[test]
fn max_and_min_of_no_characters() {
    // q: "\000" and "\377". O's 0xFF is the character U+00FF, which it displays as itself.
    check(&[("max \"\"", "\"\\000\""), ("min \"\"", "\"\u{ff}\"")]);
}

#[test]
fn max_and_min_reject_symbol_vectors() {
    check(&[("max `a`c`b", "'type"), ("min `a`c`b", "'type")]);
}

#[test]
fn max_and_min_work_item_wise_over_general_lists() {
    check(&[
        ("max (1 5;3 2)", "3 5"),
        ("max (1 0N;3 4)", "3 4"),
        ("max (1 2;3)", "3 3"),
        ("min (1 2;3)", "1 2"),
        // a long meeting a float gives a float, as in q
        ("max (1;2.5)", "2.5"),
        ("max (3;2.5)", "3f"),
        ("min (3;2.5)", "2.5"),
        ("min (1;2.5)", "1f"),
        ("max (1 2;3 4 5)", "'length"),
        ("max (1 2;`a`b)", "'type"),
    ]);
}

#[test]
fn avg_is_always_a_float() {
    check(&[
        ("avg 1 2 3 4", "2.5"),
        ("avg 1 0N 3", "2f"),
        ("avg 0#0", "0n"),
        ("avg 0#0f", "0n"),
        ("avg 0N 0N", "0n"),
        ("avg 0n 3f", "3f"),
        ("avg 0n 0n", "0n"),
        ("avg 1 2.5", "1.75"),
        ("avg 1 2f", "1.5"),
        ("avg 5", "5f"),
        ("avg 2.5", "2.5"),
        ("avg 0N", "0n"),
        ("avg 1b", "1f"),
        ("avg 101b", "0.6666667"),
    ]);
}

#[test]
fn avg_of_a_general_list_is_item_wise() {
    check(&[
        ("avg (1 2;3 4)", "2 3f"),
        // the null item is not skipped, as in q
        ("avg (1 0N;3 4)", "2 0n"),
        ("avg (1;2.5)", "1.75"),
        ("avg ()", "0n"),
        ("avg (1 2;3 4 5)", "'length"),
    ]);
}

#[test]
fn avg_rejects_characters_and_symbols() {
    // Deviation: q averages character codes (`avg "ab"` is 97.5); O treats them as non-numbers.
    check(&[
        ("avg `a`b", "'type"),
        ("avg `a", "'type"),
        ("avg \"ab\"", "'type"),
        ("avg \"a\"", "'type"),
    ]);
}

#[test]
fn avg_does_not_overflow() {
    // Deviation: q sums in long and wraps (`avg 9223372036854775806 9223372036854775806` is
    // -2f); O sums in float.
    assert_eq!(
        run("avg 9223372036854775806 9223372036854775806"),
        "9.223372e+18"
    );
}

#[test]
fn aggregates_take_exactly_one_argument() {
    for name in ["sum", "prd", "min", "max", "avg"] {
        assert_eq!(run(&format!("{name}[1;2]")), "'rank", "{name}[1;2]");
    }
}

// Q for Mortals 3e (code.kx.com/q4m3).

#[test]
fn q4m_ch1_s1_11_functions_on_lists() {
    check(&[
        ("sum 1+til 10", "55"),
        ("prd 1+til 10", "3628800"),
        ("max 20 10 40 30", "40"),
        ("min 20 10 40 30", "10"),
    ]);
}

#[test]
fn q4m_ch3_s3_4_5_lists_with_expressions() {
    assert_eq!(run("L2:40 50; sum L2"), "90");
}

/// Verified in q 4.1: item-wise `min`/`max` over a nested list keep boolean items boolean.
#[test]
fn max_and_min_over_nested_booleans_stay_boolean() {
    check(&[
        ("min (1b;(0b;1b))", "01b"),
        ("max (1b;(0b;1b))", "11b"),
        ("max (1b;0b)", "1b"),
    ]);
}

/// Verified in q 4.1: general-list `min` and `max` fold items with `&` and `|`, where nulls
/// are the lowest value (unlike a simple vector, where nulls are skipped).
#[test]
fn general_list_min_and_max_use_verb_null_ordering() {
    check(&[
        ("min (1 0N;5 6)", "1 0N"),
        ("min (1.5 0n;2 3)", "1.5 0n"),
        ("min (0N 2;3 0N)", "0N 0N"),
        ("min (1 2;0N)", "0N 0N"),
        ("min (2;1 0N)", "1 0N"),
        ("min (1 0N;0N 0N)", "0N 0N"),
        ("min (1b;2 0N)", "1 0N"),
        ("min (1.5;2 0N)", "1.5 0n"),
        ("min (1 2;3 4;0N 1)", "0N 1"),
        ("min (0w;1 0n)", "1 0n"),
        ("(min ((1 0N;2 3);(0 5;0N 1)))~(0 0N;0N 1)", "1b"),
        ("max (1 0N;3 4)", "3 4"),
        ("max (0N 2;3 0N)", "3 2"),
        ("max (1 0N;0N 0N)", "1 0N"),
        ("max (0N 0N;0N 0N)", "0N 0N"),
        ("max (1.5;2 0N)", "2 1.5"),
        ("(max ((1 0N;2 3);(0 5;0N 1)))~(1 5;2 3)", "1b"),
        ("min (\"ab\";\"ba\")", "\"aa\""),
        ("max (\"ab\";\"ba\")", "\"bb\""),
        ("min (`a`b;`b`a)", "'type"),
        ("min (1;`a)", "'type"),
        ("min (0N;(0N;0N))", "0N 0N"),
        ("(1 0N)&5 6", "1 0N"),
        ("max (1;\"a\")", "'type"),
    ]);
}

/// Verified in q 4.1: a one-item list is its item, as in q.
#[test]
fn one_item_general_list_aggregates() {
    check(&[
        ("sum enlist \"ab\"", "\"ab\""),
        ("max enlist `a`b", "`a`b"),
        ("min enlist 1 0N", "1 0N"),
        ("sum enlist 1 0N", "1 0N"),
        ("prd enlist 1 0N", "1 0N"),
        ("avg enlist 1 0N", "1 0n"),
        ("avg enlist `a`b", "'type"),
    ]);
}
