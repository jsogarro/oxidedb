//! Dyadic `|` (max, "or") and `&` (min, "and"): atomic, null lowest, bool with bool stays bool.
//! Every expected value is a row of the issue's q 4.1 verification comment or a fresh q 4.1 run.

use oxidedb::Interpreter;

fn ev(src: &str) -> String {
    match Interpreter::new().eval_line(src) {
        Ok(Some(v)) => v.to_string(),
        Ok(None) => String::new(),
        Err(e) => e.to_string(),
    }
}

fn check(rows: &[(&str, &str)]) {
    for (src, want) in rows {
        assert_eq!(ev(src), *want, "{src}");
    }
}

#[test]
fn issue_table() {
    check(&[
        ("1 2 3&2", "1 2 2"),
        ("1 2 3|2", "2 2 3"),
        ("1b&0b", "0b"),
        ("1b|0b", "1b"),
        ("1b|2", "2"),
        ("2&3.5", "2f"),
        ("0N&5", "0N"),
        ("0N|5", "5"),
        ("\"ab\"|\"ba\"", "\"bb\""),
        ("`a|`b", "'type"),
        ("1 2&1 2 3", "'length"),
    ]);
}

// Q for Mortals 3e, Ch 4 §4.5 "Greater and Lesser & |".
#[test]
fn q4m_greater_and_lesser() {
    check(&[
        ("42|43", "43"),
        ("98.6&101.9", "98.6"),
        ("0b|1b", "1b"),
        ("1b&0b", "0b"),
        ("\"a\"|\"z\"", "\"z\""),
        ("`a|`z", "'type"),
        ("2|0 1 2 3 4", "2 2 2 3 4"),
        ("11010101b&01100101b", "01000101b"),
        ("\"zaphod\"|\"arthur\"", "\"zrthur\""),
    ]);
}

// Q for Mortals 3e, Ch 4 §4.10 "Operations on infinities and nulls".
#[test]
fn q4m_infinities_and_nulls() {
    check(&[
        ("-42&0N", "0N"),
        ("0w|0n", "0w"),
        ("-0w&0n", "0n"),
        ("0n|0N", "0n"),
    ]);
}

// Deviation: O has no byte or int type and no `0W` literal, so these book rows
// (`42|0x2b`, `42|0W`, `0Wi&0W`) cannot be written; O reports the literal.
#[test]
fn q4m_rows_with_unsupported_literals() {
    assert_eq!(ev("42|0x2b"), "'parse: invalid literal: 0x...");
    assert_eq!(ev("42|0W"), "'nyi: 0W (long infinity)");
    assert_eq!(ev("0Wi&0W"), "'parse: invalid literal: 0W...");
}

// q 4.1: 0N|2.5 -> 2.5, 0N&2.5 -> 0n, 1b|2.5 -> 2.5, 1b&2.5 -> 1f, 1 0N&2.5 -> 1 0n
#[test]
fn mixed_numeric_types_widen() {
    check(&[
        ("0N|2.5", "2.5"),
        ("0N&2.5", "0n"),
        ("1b|2.5", "2.5"),
        ("1b&2.5", "1f"),
        ("1 0N&2.5", "1 0n"),
        ("2.5|1 2 3", "2.5 2.5 3"),
        ("0n&1 2f", "0n 0n"),
        ("0w&1b", "1f"),
        ("0b|1 2", "1 2"),
    ]);
}

// q 4.1: 10b|01b -> 11b, 10b&01b -> 00b, "a"&"b" -> "a", "ab"&"ba" -> "aa"
#[test]
fn same_type_results_keep_their_type() {
    check(&[
        ("10b|01b", "11b"),
        ("10b&01b", "00b"),
        ("\"a\"&\"b\"", "\"a\""),
        ("\"ab\"&\"ba\"", "\"aa\""),
    ]);
}

// q 4.1: (1;2 3)|2 prints "2" then "2 3"; (1;2 3)&(0;5 1) prints "0" then "2 1"
#[test]
fn general_lists_recurse() {
    check(&[("(1;2 3)|2", "2\n2 3"), ("(1;2 3)&(0;5 1)", "0\n2 1")]);
}

// q 4.1: 1 2&"abc", `a`b|1 2 3 and 1 2|(1;2;3) are 'length; 1 2 3|`a is 'type.
// Deviation: q answers char with number ("a"|1 is "a"); O keeps 'type, as for comparison.
#[test]
fn length_is_checked_before_type_and_char_with_number_is_type() {
    check(&[
        ("1 2&\"abc\"", "'length"),
        ("`a`b|1 2 3", "'length"),
        ("1 2|(1;2;3)", "'length"),
        ("1 2 3|`a", "'type"),
        ("\"a\"|1", "'type"),
        ("1|\"a\"", "'type"),
        ("\"a\"|1b", "'type"),
        ("(1;\"a\")|2", "'type"),
        ("(1;`a)|`b", "'type"),
    ]);
}

#[test]
fn works_with_names_and_chains() {
    let mut i = Interpreter::new();
    i.eval_line("v:1 5 3").unwrap();
    assert_eq!(i.eval_line("v|2&4").unwrap().unwrap().to_string(), "2 5 3");
}
