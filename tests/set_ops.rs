//! `distinct`, dyadic `?` (find) and the keywords `in except inter union`. Every expected
//! result is a row of the verification comment on issue #115 or was run in q 4.1; where O
//! differs from q on purpose the test says so.

use oxidedb::Interpreter;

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

/// Shape-exact comparison through `~`, for results (empty vectors, mixed lists) whose display
/// is not what the test is about.
fn matches(rows: &[&str]) {
    for src in rows {
        assert_eq!(run(src), "1b", "{src}");
    }
}

#[test]
fn distinct_keeps_first_occurrences() {
    check(&[
        ("distinct 1 2 1 3 2", "1 2 3"),
        ("distinct 1 0N 0N 2", "1 0N 2"),
        ("distinct 10110b", "10b"),
        ("distinct `a`b`a", "`a`b"),
        (r#"distinct "abca""#, r#""abc""#),
        ("distinct 5", "'type"),
    ]);
    matches(&[
        "(distinct 0n 0n 1f)~0n 1f",
        "(distinct 0#0)~0#0",
        "(distinct ())~()",
        "(distinct (1;2;1;`a;`a))~(1;2;`a)",
        "(distinct (1 2;1 2;3))~(1 2;3)",
    ]);
}

#[test]
fn find_returns_first_index_or_the_count() {
    check(&[
        ("10 20 30?20", "1"),
        ("10 20 30?40", "3"),
        ("10 20 30?20 40", "1 3"),
        ("`a`b`c?`b", "1"),
        (r#""abc"?"c""#, "2"),
        (r#""abc"?"cx""#, "2 3"),
        ("`a`b?`b`z", "1 2"),
        ("1 0N 3?0N", "1"),
        ("1 2 3?0N", "3"),
        ("1 2 1?1", "0"),
        ("1 2 3?2 4", "1 3"),
        ("1 2 3?1 2 3", "0 1 2"),
        ("101b?0b", "1"),
        ("101b?01b", "1 0"),
        ("()?1", "0"),
        ("()?1 2", "0 0"),
    ]);
    matches(&["(1 2 3?())~0#0", "((0#0)?1)~0"]);
}

#[test]
fn find_is_type_strict() {
    for src in [
        "1 2 3?2f",
        "1 2 3?2 3f",
        "1 2 3?`a",
        r#""abc"?1"#,
        r#"`a`b?"a""#,
        "1 2 3?1b",
        "01b?1",
        "1 2 3?0n",
        "1 2 3f?2",
        "(0#0)?1f",
        "1 2 3?1#0f",
        "(0#0)?1#0f",
        "1 2 3?0#0f",
        "(0#0f) in 1 2 3",
        r#""" except 1 2 3"#,
        "(0#0f) inter 1 2 3",
        "(0#0) in 1 2f",
    ] {
        assert_eq!(run(src), "'type", "{src}");
    }
    // Atom haystack still returns an empty boolean vector for an empty typed vector needle,
    // and `()` still matches any typed haystack.
    matches(&[
        r#"("" in 1)~0#0b"#,
        "(1 2 3?())~0#0",
        "(() in 1 2 3)~0#0b",
    ]);
}

#[test]
fn find_in_a_general_list_matches_whole_items() {
    check(&[
        ("(10;`a;2f)?2f", "2"),
        ("(10;`a;2f)?`a`b", "1 3"),
        ("(1;2f)?(1;2f)", "0 1"),
        ("(1 2;3 4)?(3 4;1 2)", "1 0"),
    ]);
}

#[test]
fn roll_and_deal_are_not_yet_implemented() {
    check(&[("3?10", "'nyi: roll"), ("5?1 2 3", "'nyi: roll")]);
}

// Deviation: q finds a whole vector or atom-list among the items of a list of lists
// (`(1 2;3 4)?1 2` and `((1;2f);(3;4f))?(1;2f)` are `0`, `(1;2f) in ((1;2f);(3;4f))` is `1b`,
// `((1;2f);(3;4f)) except (1;2f)` is `'type`) but item-wise in other lists; O has no rule for
// telling them apart yet.
#[test]
fn a_vector_against_a_list_of_lists_is_nyi() {
    check(&[
        ("(1 2;3 4)?1 2", "'nyi: a vector against a list of lists"),
        ("in[1 2;(1 2;3)]", "'nyi: a vector against a list of lists"),
        (
            "((1;2f);(3;4f))?(1;2f)",
            "'nyi: a vector against a list of lists",
        ),
        (
            "(1;2f) in ((1;2f);(3;4f))",
            "'nyi: a vector against a list of lists",
        ),
        (
            "((1;2f);(3;4f)) except (1;2f)",
            "'nyi: a vector against a list of lists",
        ),
        (
            "(1;2f) except ((1;2f);(3;4f))",
            "'nyi: a vector against a list of lists",
        ),
        (
            "((1;2f);(3;4f)) inter (1;2f)",
            "'nyi: a vector against a list of lists",
        ),
        (
            "(1;2f) inter ((1;2f);(3;4f))",
            "'nyi: a vector against a list of lists",
        ),
    ]);
}

#[test]
fn in_tests_each_item_of_x() {
    check(&[
        ("in[2;1 2 3]", "1b"),
        ("in[1 4;1 2 3]", "10b"),
        (r#"in["a";"abc"]"#, "1b"),
        ("in[5;1 2 3]", "0b"),
        ("in[1;()]", "0b"),
        ("in[1 2;()]", "00b"),
        ("in[1;2]", "0b"),
        ("in[1 2;2]", "01b"),
        ("in[1;2 1]", "1b"),
        ("in[(1 2;3);(1 2;4)]", "10b"),
        ("in[1 0N;0N 2]", "01b"),
        ("1b in 101b", "1b"),
        ("10b in 11b", "10b"),
        ("in[2f;1 2 3]", "'type"),
        ("in[`a;1 2 3]", "'type"),
        ("in[1 2f;1 2 3]", "'type"),
    ]);
    matches(&["in[();1 2]~0#0b"]);
}

#[test]
fn except_drops_items_found_in_y() {
    check(&[
        ("except[1 2 3 2;2]", "1 3"),
        ("except[1 2 3 2 1;2]", "1 3 1"),
        ("except[1 2 3;5 6]", "1 2 3"),
        ("except[1 2 3;2 3]", ",1"),
        ("except[`a`b;`a]", ",`b"),
        ("101b except 1b", ",0b"),
        ("101b except 0b", "11b"),
        (r#""abcb" except "b""#, r#""ac""#),
        ("except[1 2;()]", "1 2"),
        ("except[1;1]", "'type"),
        ("except[1 2 3;`a]", "'type"),
        ("except[1 2;1 2f]", "'type"),
    ]);
    matches(&[
        "except[1 2 3;1 2 3]~0#0",
        "except[1 2 3;1 2 3 4]~0#0",
        "except[();1]~()",
    ]);
}

#[test]
fn inter_keeps_items_of_x_found_in_y() {
    check(&[
        ("inter[1 2 3;2 3 4]", "2 3"),
        ("inter[1 2 2 3;2 2]", "2 2"),
        ("inter[3 2 1;1 2 3 4]", "3 2 1"),
        ("inter[1 2 2;2 2 2]", "2 2"),
        ("inter[1 2;2]", ",2"),
        ("inter[(1;`a);(`a;2)]", ",`a"),
        ("101b inter 1b", "11b"),
        (r#""abcb" inter "bc""#, r#""bcb""#),
        ("inter[1;1]", "'type"),
        ("inter[1 2;`a]", "'type"),
    ]);
    matches(&[
        "inter[1 2;3 4]~0#0",
        "inter[1 2;()]~0#0",
        "inter[();1 2]~()",
    ]);
}

// Deviation: when the right operand is an atom, q 4.1 treats `in`, `except` and `inter` as
// `x=y` (coercing numeric types and descending into nested lists: `except[1 2 3;2f]` is `1 3`,
// `inter[1 2 3;2f]` is `,2`, `1 2 3 in 1f` is `100b`, `101b in 1` is `101b`, `2f in 2` is `1b`,
// `1 2 3 except 1b` is `2 3`, and `(1 2;3) in 3` is `(00b;1b)`; with a vector on the right,
// `in[2f;1 2 3]` is `'type` in q too). O treats an atom on the right like a one-item typed
// haystack, so all of these are `'type`.
#[test]
fn atom_right_operand_of_other_numeric_type_or_nested_left_is_type() {
    check(&[
        ("except[1 2 3;2f]", "'type"),
        ("inter[1 2 3;2f]", "'type"),
        ("1 2 3 in 1f", "'type"),
        ("101b in 1", "'type"),
        ("2f in 2", "'type"),
        ("1 2 3 except 1b", "'type"),
        ("(1 2;3) in 3", "'type"),
    ]);
}

// Deviation: a character never meets a number in O, so looking numbers up in a character vector
// is `'type` (`1 2 3 in "a"` is `000b` and `1 2 3 except "a"` is `1 2 3` in q 4.1).
#[test]
fn numbers_against_a_character_vector_are_type() {
    check(&[
        (r#"1 2 3 in "a""#, "'type"),
        (r#"1 2 3 except "a""#, "'type"),
    ]);
}

#[test]
fn union_is_the_distinct_join() {
    check(&[
        ("union[1 2;2 3]", "1 2 3"),
        ("union[1 2 1;2 3 3]", "1 2 3"),
        ("union[`a`b;`b`c]", "`a`b`c"),
        (r#"union["ab";"bc"]"#, r#""abc""#),
        ("union[1 0N;0N 2]", "1 0N 2"),
        ("union[1;2]", "1 2"),
        ("union[1;1]", ",1"),
        ("union[1 2;3]", "1 2 3"),
        ("union[1;2 3]", "1 2 3"),
        ("union[();1 2]", "1 2"),
        ("union[1 2;()]", "1 2"),
        ("101b union 010b", "10b"),
        ("11b union 00b", "10b"),
    ]);
    matches(&[
        "union[();()]~()",
        "union[1 2;3f]~(1;2;3f)",
        "union[1 2;`a]~(1;2;`a)",
        "union[(1;`a);(`a;2)]~(1;`a;2)",
    ]);
}

#[test]
fn union_of_same_type_vectors_does_not_cap_the_joined_intermediate() {
    check(&[
        ("count (6000000#1) union 6000000#1", "1"),
        ("(6000000#1) union 6000000#1", ",1"),
    ]);
}

#[test]
fn union_with_atom_operand_uses_streaming_path() {
    check(&[
        ("1 2 union 2", "1 2"),
        ("2 union 1 2", "2 1"),
        ("1 union 1", ",1"),
        ("(0#0) union 1", ",1"),
        ("1 union 0#0", ",1"),
        ("(0#0) union 1f", ",1f"),
        ("1f union 0#0", ",1f"),
    ]);
    let mut i = Interpreter::new();
    i.eval_line("x:10000000#1").unwrap();
    for (src, want) in [
        ("count x union 1#2", "2"),
        ("count x union 2", "2"),
        ("count 2 union x", "2"),
        ("x union 2", "1 2"),
        ("2 union x", "2 1"),
    ] {
        assert_eq!(
            i.eval_line(src).unwrap().unwrap().to_string(),
            want,
            "{src}"
        );
    }
}

// Q for Mortals 3e, Ch 3 §3.9.6 Find.
#[test]
fn q4m_ch3_3_9_6_find() {
    check(&[
        ("1001 1002 1003?1002", "1"),
        ("1001 1002 1003?1004", "3"),
        // the book leaves this cell blank; the value is from q 4.1
        ("1001 1002 1003?1003 1001", "2 0"),
    ]);
}

// Q for Mortals 3e, Ch 3 §3.12.2 distinct.
#[test]
fn q4m_ch3_3_12_2_distinct() {
    check(&[("distinct 1 2 3 2 3 4 6 4 3 5 6", "1 2 3 4 6 5")]);
}

/// Fewer needles than haystack (needle-keyed path): duplicate needles and absent needles must
/// match q 4.1 across `in`, `?`, `except` and `inter`. Every row verified in q 4.1.
#[test]
fn needle_keyed_path_handles_duplicates_and_absent_needles() {
    check(&[
        ("(1 2 1 9 2) in 0 1 2 3 4 5 6 7 8", "11101b"),
        ("(9 10 9) in 0 1 2 3 4 5 6 7 8", "000b"),
        ("(1 2 1) in 0 1 2 3 4 5 6 7 8", "111b"),
        ("(0 1 2 3 4 5 6 7 8)?1 2 1 9 2", "1 2 1 9 2"),
        ("(0 1 2 3 4 5 6 7 8)?9 10 9", "9 9 9"),
        ("(0 1 2 3 4 5 6 7 8)?1 2 1", "1 2 1"),
        ("(1 2 1 2 3 4 5)?2 9 2", "1 7 1"),
        ("(1 2 1 9 2) except 0 1 2 3 4 5 6 7 8", ",9"),
        ("(9 10 9) except 0 1 2 3 4 5 6 7 8", "9 10 9"),
        ("(1 2 1 9 2) inter 0 1 2 3 4 5 6 7 8", "1 2 1 2"),
        ("(1 2 1) inter 0 1 2 3 4 5 6 7 8", "1 2 1"),
        (
            "((neg 0f),0n,(neg 0f),9f) in 0.0 1.0 2.0 0n 3.0 4.0 5.0",
            "1110b",
        ),
        (
            "(0.0 1.0 2.0 0n 3.0 4.0 5.0)?((neg 0f),0n,(neg 0f),9f)",
            "0 3 0 7",
        ),
        ("(`a`z`a) in `b`a`c`d`e`f", "101b"),
        ("(`b`a`c`d`e`f)?`a`z`a", "1 6 1"),
    ]);
    matches(&[
        "((1 2 1) except 0 1 2 3 4 5 6 7 8)~0#0",
        "((9 10 9) inter 0 1 2 3 4 5 6 7 8)~0#0",
    ]);
}

/// One typed vector of `items` and a needle list to try on it.
struct Agree {
    typed: &'static str,
    items: &'static [&'static str],
    /// An item of another type, which keeps the same items in a general list.
    marker: &'static str,
    needles: &'static [&'static str],
}

/// The typed find path (keyed by bits) and the general one (keyed by `Value`) must give the same
/// answers on the same items, including the floats `-0.0` and `0n` that `float_key` folds.
#[test]
fn typed_and_general_find_paths_agree() {
    let cases = [
        Agree {
            typed: "0.0 -0.0 0n 1.5",
            items: &["0.0", "-0.0", "0n", "1.5"],
            marker: "`z",
            needles: &["-0.0", "0n", "1.5", "2.5", "0n 1.5 -0.0 2.5", "0#0."],
        },
        Agree {
            typed: "1 0N 3",
            items: &["1", "0N", "3"],
            marker: "`z",
            needles: &["0N", "3", "2", "3 0N 7", "0#0"],
        },
        Agree {
            typed: "`a`b`a",
            items: &["`a", "`b", "`a"],
            marker: "1b",
            needles: &["`b", "`c", "`a`c", "0#`"],
        },
    ];
    for c in &cases {
        let n = c.items.len();
        let typed = format!("({})", c.typed);
        let general = format!("({};{})", c.items.join(";"), c.marker);
        let marked_first = format!("({};{})", c.marker, c.items.join(";"));
        assert_eq!(
            run(&format!("distinct {typed}")),
            run(&format!("-1_distinct {general}"))
        );
        for needle in c.needles {
            // an absent needle is `count x`, one more for the marker
            let same = |typed_src: String, general_src: String| {
                let answer = run(&typed_src);
                assert!(!answer.starts_with('\''), "{typed_src}: {answer}");
                assert_eq!(
                    answer,
                    run(&general_src),
                    "{typed_src} against {general_src}"
                );
            };
            same(
                format!("{typed}?{needle}"),
                format!("{n}&{general}?{needle}"),
            );
            same(
                format!("{needle} in {typed}"),
                format!("{needle} in {general}"),
            );
            same(
                format!("((),{needle}) except {typed}"),
                format!("((),{needle}) except {general}"),
            );
            same(
                format!("((),{needle}) inter {typed}"),
                format!("((),{needle}) inter {general}"),
            );
            same(
                format!("{typed} union {needle}"),
                format!("1_distinct {marked_first},{needle}"),
            );
        }
    }
}
