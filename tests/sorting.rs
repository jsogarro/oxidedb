//! `asc desc iasc idesc`. Every expected result is a row of the verification comment on
//! issue #116 or was run in q 4.1; where O differs from q on purpose the test says so.

use oxidedb::{Column, Interpreter, Value};
use std::rc::Rc;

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

fn is_empty_list(src: &str) -> bool {
    matches!(
        Interpreter::new().eval_line(src),
        Ok(Some(Value::List(items))) if items.is_empty()
    )
}

fn is_empty_long_vector(src: &str) -> bool {
    Interpreter::new().eval_line(src).unwrap()
        == Some(Value::Vector(Rc::new(Column::Long(Vec::new()))))
}

#[test]
fn asc_and_desc_sort_long_vectors() {
    check(&[
        ("asc 3 1 2", "1 2 3"),
        ("desc 3 1 2", "3 2 1"),
        ("asc 1 2 3 3 2 1", "1 1 2 2 3 3"),
    ]);
}

#[test]
fn asc_book_example() {
    // Q for Mortals 3e, Ch 8 §8.8.1 Sorted: the book prints `` `s#1 2 4 8 ``.
    // Deviation: O has no attributes, so the leading `` `s# `` is not printed.
    check(&[("asc 2 1 8 4", "1 2 4 8")]);
}

#[test]
fn nulls_sort_first() {
    check(&[("asc 2 0N 1", "0N 1 2"), ("desc 0N 1 -5", "1 -5 0N")]);
}

#[test]
fn iasc_and_idesc_give_the_sorting_positions() {
    check(&[
        ("iasc 3 1 2", "1 2 0"),
        ("idesc 3 1 2", "0 2 1"),
        ("iasc 0N 1 -5", "0 2 1"),
        ("idesc 0N 1 -5", "1 2 0"),
    ]);
}

#[test]
fn idesc_is_stable_for_equal_items() {
    // equal items keep their original order, so `idesc` is not `reverse iasc`
    check(&[
        ("idesc 2 1 2 1", "0 2 1 3"),
        ("iasc 2 1 2 1", "1 3 0 2"),
        ("idesc 1 1 1", "0 1 2"),
        ("idesc `b`a`c`a", "2 0 1 3"),
    ]);
}

#[test]
fn symbols_characters_and_booleans() {
    check(&[
        ("asc `b`a", "`a`b"),
        ("asc `b`a`c`a", "`a`a`b`c"),
        ("asc \"cab\"", "\"abc\""),
        ("desc \"cab\"", "\"cba\""),
        ("iasc `b`a", "1 0"),
        ("iasc \"cab\"", "1 2 0"),
        ("asc 101b", "011b"),
        ("desc 101b", "110b"),
        ("iasc 101b", "1 0 2"),
        ("idesc 1010b", "0 2 1 3"),
    ]);
}

#[test]
fn float_nulls_sort_first() {
    check(&[
        ("iasc 0n 1 -5f", "0 2 1"),
        ("iasc 0n 0n 1f", "0 1 2"),
        ("asc 0n 1.0 -0.0 0.0 0n -0.0 1.0", "0n 0n -0 0 -0 1 1"),
        ("desc 0n 1.0 -0.0 0.0 0n -0.0 1.0", "1 1 -0 0 -0 0n 0n"),
        ("asc 3 1 2f", "1 2 3f"),
        ("desc 3 1 0w -0w 2f", "0w 3 2 1 -0w"),
    ]);
}

#[test]
fn iasc_and_idesc_preserve_position_order_on_ties_and_nulls() {
    // every row verified in q 4.1
    check(&[
        ("iasc 0N 2 0N 1 2", "0 2 3 1 4"),
        ("idesc 0N 2 0N 1 2", "1 4 3 0 2"),
        ("iasc 0n 1.0 -0.0 0.0 0n -0.0 1.0", "0 4 2 3 5 1 6"),
        ("idesc 0n 1.0 -0.0 0.0 0n -0.0 1.0", "1 6 2 3 5 0 4"),
        ("iasc (neg 0f),0f,(neg 0f),0f", "0 1 2 3"),
        ("idesc (neg 0f),0f,(neg 0f),0f", "0 1 2 3"),
        ("iasc ``b``a`b", "0 2 3 1 4"),
        ("idesc ``b``a`b", "1 4 3 0 2"),
        ("iasc \" b a b\"", "0 2 4 3 1 5"),
        ("idesc \" b a b\"", "1 5 3 0 2 4"),
        ("iasc 10101b", "1 3 0 2 4"),
        ("idesc 10101b", "0 2 4 1 3"),
    ]);
}

#[test]
fn an_atom_is_a_rank_error() {
    // q 4.1 gives 'rank, not 'type
    check(&[
        ("asc 5", "'rank"),
        ("desc 5", "'rank"),
        ("iasc 5", "'rank"),
        ("idesc 5", "'rank"),
        ("asc `a", "'rank"),
        ("asc \"a\"", "'rank"),
    ]);
}

#[test]
fn empty_inputs() {
    assert!(is_empty_long_vector("asc 0#0"));
    assert!(is_empty_long_vector("iasc 0#0"));
    assert!(is_empty_long_vector("idesc 0#0"));
    // q: `asc ()` and `desc ()` are `()`, `iasc ()` and `idesc ()` are an empty long vector
    assert!(is_empty_list("asc ()"));
    assert!(is_empty_list("desc ()"));
    assert!(is_empty_long_vector("iasc ()"));
    assert!(is_empty_long_vector("idesc ()"));
}

#[test]
fn a_general_list_of_one_type_sorts_by_the_total_order() {
    // every item a long vector: lexicographic, a prefix first (q 4.1 agrees)
    check(&[
        ("asc (3 1;1 2;1 1)", "1 1\n1 2\n3 1"),
        ("desc (3 1;1 2;1 1)", "3 1\n1 2\n1 1"),
        ("iasc (3 1;1 2;1 1)", "2 1 0"),
        ("idesc (3 1;1 2;1 1)", "0 1 2"),
        ("asc (1 2 3;1 2;1 2 0)", "1 2\n1 2 0\n1 2 3"),
        ("iasc (1 2 3;1 2;1 2 0)", "1 2 0"),
        ("asc (0N 1;1 2)", "  1\n1 2"),
        ("asc (`b`a;`a`c)", "a c\nb a"),
    ]);
    // every item a character vector
    check(&[("asc (\"abc\";\"abd\";\"ab\")", "\"ab\"\n\"abc\"\n\"abd\"")]);
}

#[test]
fn a_general_list_of_general_lists_sorts_item_by_item() {
    // q 4.1 sorts these too
    assert_eq!(run("asc ((1;`a);(0;`b))"), "0 `b\n1 `a");
    assert_eq!(run("iasc ((1;`a);(0;`b))"), "1 0");
    assert_eq!(run("iasc ((1;`a);(1;`b);(0;`c))"), "2 0 1");
}

#[test]
fn a_mixed_general_list_is_nyi() {
    // Deliberate deviation: q 4.1 is inconsistent here (`asc (1;`a)` returns the list unchanged,
    // `asc (`a;1)` is 'type, `iasc (1;`a)` is `0 1`), and it orders a list of a long vector and a
    // symbol vector by type. O refuses every list whose items differ in type or shape, at every
    // depth of nested general lists.
    for src in [
        "asc (1;`a)",
        "asc (`a;1)",
        "desc (1;`a)",
        "iasc (1;`a)",
        "idesc (1;`a)",
        "asc (1;1.5)",
        "asc (1;1b)",
        "asc (1 2;`a`b)",
        "iasc (1 2;1.5 2)",
        "asc (1 2;3)",
        "asc (1 2 3;4)",
        "asc (1 2;(1;`a))",
        "asc ((1;2f);(99f;2))",
        "desc ((1;2f);(99f;2))",
        "iasc ((1;2f);(99f;2))",
        "idesc ((1;2f);(99f;2))",
        "asc ((1;`a);(`b;1))",
        "desc ((1;`a);(`b;1))",
        "iasc ((1;`a);(`b;1))",
        "idesc ((1;`a);(`b;1))",
        "asc ((1 2;`a);(3;`a))",
        "asc ((1;`a);(0;`b;2))",
    ] {
        assert_eq!(run(src), "'nyi: sort of a mixed list", "{src}");
    }
}

#[test]
fn a_sorted_name_reads_back() {
    // an assignment prints nothing, so read the value back by name
    let mut i = Interpreter::new();
    assert_eq!(i.eval_line("v:3 1 2").unwrap(), None);
    assert_eq!(i.eval_line("asc v").unwrap().unwrap().to_string(), "1 2 3");
    assert_eq!(i.eval_line("v").unwrap().unwrap().to_string(), "3 1 2");
    assert_eq!(
        i.eval_line("v idesc v").unwrap().unwrap().to_string(),
        "3 2 1"
    );
}
