//! `x^y` (fill) and `x_y` (drop, cut, remove item). Every expected value was run in q 4.1
//! (issue #113 and its verification comment) unless a test names a deliberate deviation.
use oxidedb::types::atom::Atom;
use oxidedb::types::column::Column;
use oxidedb::types::sym::Sym;
use oxidedb::types::value::Value;
use oxidedb::{Interpreter, QError};
use std::rc::Rc;

fn eval(src: &str) -> Result<Value, QError> {
    Interpreter::new()
        .eval_line(src)
        .map(|v| v.expect("a value"))
}

fn ok(src: &str) -> Value {
    eval(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn err(src: &str) -> QError {
    eval(src).expect_err(src)
}

fn long(n: i64) -> Value {
    Value::Atom(Atom::Integer(n))
}
fn float(x: f64) -> Value {
    Value::Atom(Atom::Float(x))
}
fn sym(s: &str) -> Value {
    Value::Atom(Atom::Symbol(Sym::intern(s)))
}
fn bv(xs: &[bool]) -> Value {
    Value::Vector(Rc::new(Column::Bool(xs.to_vec())))
}
fn lv(xs: &[i64]) -> Value {
    Value::Vector(Rc::new(Column::Long(xs.to_vec())))
}
fn fv(xs: &[f64]) -> Value {
    Value::Vector(Rc::new(Column::Float(xs.to_vec())))
}
fn cv(s: &str) -> Value {
    Value::Vector(Rc::new(Column::Char(s.chars().collect())))
}
fn sv(names: &[&str]) -> Value {
    Value::Vector(Rc::new(Column::Sym(
        names.iter().map(|n| Sym::intern(n)).collect(),
    )))
}
fn list(items: Vec<Value>) -> Value {
    Value::List(Rc::new(items))
}
// ---- ^ fill -------------------------------------------------------------------------------

#[test]
fn fill_atom_into_the_nulls_of_a_vector() {
    // issue table, q 4.1
    assert_eq!(ok("0^1 0N 3"), lv(&[1, 0, 3]));
    assert_eq!(ok("0^0N"), long(0));
    assert_eq!(ok("0f^1 0n"), fv(&[1.0, 0.0]));
    assert_eq!(ok("0^1.5 0n"), fv(&[1.5, 0.0]));
    // a symbol and a character have their own nulls
    assert_eq!(ok("`x^`a``b"), sv(&["a", "x", "b"]));
    assert_eq!(ok("\"x\"^\"a b\""), cv("axb"));
}

#[test]
fn fill_a_non_null_right_operand_is_kept() {
    assert_eq!(ok("`x^`a"), sym("a"));
    assert_eq!(ok("`x^`"), sym("x"));
    assert_eq!(ok("0^1 2 3"), lv(&[1, 2, 3]));
    assert_eq!(ok("\"a\"^\"b\""), Value::Atom(Atom::Character('b')));
}

#[test]
fn fill_vector_by_vector_is_item_wise() {
    assert_eq!(ok("1 2 3^0N 5 0N"), lv(&[1, 5, 3]));
    assert_eq!(ok("0 1^(0N;2)"), lv(&[0, 2]));
    assert_eq!(err("1 2 3^1 2"), QError::Length);
    assert_eq!(err("1 2 3^0#0"), QError::Length);
}

#[test]
fn fill_long_meeting_float_gives_float() {
    // q 4.1: the whole result is float, even where the right operand is a long
    assert_eq!(ok("1 2 3^0N 5 0n"), fv(&[1.0, 5.0, 3.0]));
    assert_eq!(ok("1f^1 0N"), fv(&[1.0, 1.0]));
    assert_eq!(ok("1.5^1 0N"), fv(&[1.0, 1.5]));
    assert_eq!(ok("1f^2"), float(2.0));
    assert_eq!(ok("1^2.5"), float(2.5));
    assert_eq!(ok("0^0n"), float(0.0));
    assert_eq!(ok("0f^0N"), float(0.0));
    assert_eq!(ok("1.5^0N"), float(1.5));
}

#[test]
fn fill_general_lists_go_item_wise() {
    // q 4.1: (1;5;3f)
    assert_eq!(
        ok("1 2 3^(0N;5;0n)"),
        list(vec![long(1), long(5), float(3.0)])
    );
    assert_eq!(
        ok("0^(1 0N;2 0N 3)"),
        list(vec![lv(&[1, 0]), lv(&[2, 0, 3])])
    );
    assert_eq!(ok("0^()"), list(vec![]));
    assert_eq!(err("()^1 2"), QError::Length);
    assert_eq!(err("1 2 3^(0N;5 0N)"), QError::Length);
    assert_eq!(err("0^(1;`a;0N)"), QError::Type);
    assert_eq!(err("`x^(1;`a;`)"), QError::Type);
}

#[test]
fn fill_empty_vectors() {
    assert_eq!(ok("(0#0)^0#0"), lv(&[]));
}

/// An empty result has the promoted type of both operands. Verified in q 4.1:
/// ``0.5^`long$()`` is ``` `float$() ```, and the type of ``0^`float$()`` and of
/// ``(`float$())^`long$()`` is `9h`.
#[test]
fn fill_empty_result_takes_the_promoted_type() {
    assert_eq!(ok("0.5^0#0"), fv(&[]));
    assert_eq!(ok("0^0#0."), fv(&[]));
    assert_eq!(ok("(0#0.)^0#0"), fv(&[]));
    assert_eq!(ok("0^0#0"), lv(&[]));
}

/// Verified in q 4.1: a symbol never meets another type, even against an empty vector; a
/// character with an empty boolean, long or float vector (either way) gives `""`; and a float or
/// long fill over an empty boolean vector gives `float$()` or `long$()`.
#[test]
fn fill_empty_right_operand_still_checks_the_types() {
    for src in ["1^0#`a", "`a^0#0", "`a^0#0f", "`a^0#\"a\"", "\"a\"^0#`a"] {
        assert_eq!(err(src), QError::Type, "{src}");
    }
    for src in [
        "\"a\"^0#0",
        "\"a\"^0#0b",
        "\"a\"^0#0f",
        "1^0#\"a\"",
        "1.5^0#\"a\"",
        "1b^0#\"a\"",
        "\"a\"^0#\"a\"",
    ] {
        assert_eq!(ok(src), cv(""), "{src}");
    }
    assert_eq!(ok("1.5^0#0b"), fv(&[]));
    assert_eq!(ok("1^0#0b"), lv(&[]));
    assert_eq!(
        ok("`a^0#`b"),
        Value::Vector(Rc::new(Column::Sym(Vec::new())))
    );
}

#[test]
fn fill_booleans_have_no_null() {
    assert_eq!(ok("1b^0b"), Value::Atom(Atom::Boolean(false)));
}

#[test]
fn fill_vector_left_with_atom_right_is_nyi_as_in_q() {
    for src in [
        "1 2^3",
        "1 2^0N",
        "(0#0)^3",
        "(1;2f)^0N",
        "(1;2f)^3",
        "()^3",
        "((1;2f);(3;4f))^0N 5",
    ] {
        assert_eq!(err(src), QError::Nyi("^".into()), "{src}");
    }
    assert_eq!(ok("3^1 0N"), lv(&[1, 3]));
}

#[test]
fn fill_mismatched_types_are_type_errors() {
    // q 4.1 gives `0^`a`b` and `` `a^1 `` 'type too
    for src in ["0^`a`b", "`a^0N", "`a^1"] {
        assert_eq!(err(src), QError::Type, "{src}");
    }
    // Deviation: q casts a character against a number (`"a"^1 0N` is "\001\000") and a long
    // against a date (`0^2000.01.01` is the date); O refuses every mix except long with float.
    for src in ["\"a\"^1 0N", "0^\"a \"", "0^1b", "1b^1 0N", "0f^01b"] {
        assert_eq!(err(src), QError::Type, "{src}");
    }
}

#[test]
fn fill_book_ch3_merging_with_caret() {
    // Q for Mortals 3e, Ch 3 §3.5.2 "Merging with ^": prints 100 200 30
    assert_eq!(ok("L1:10 0N 30; L2:100 200 0N; L1^L2"), lv(&[100, 200, 30]));
}

// ---- _ drop -------------------------------------------------------------------------------

#[test]
fn drop_leading_and_trailing_items() {
    assert_eq!(ok("2_1 2 3 4"), lv(&[3, 4]));
    assert_eq!(ok("-2_1 2 3 4"), lv(&[1, 2]));
    assert_eq!(ok("2_\"abcd\""), cv("cd"));
    assert_eq!(ok("0_1 2 3"), lv(&[1, 2, 3]));
    assert_eq!(ok("1b_1 2 3"), lv(&[2, 3]));
    assert_eq!(ok("0b_1 2 3"), lv(&[1, 2, 3]));
}

#[test]
fn drop_past_the_end_keeps_the_type() {
    assert_eq!(ok("5_1 2 3"), lv(&[]));
    assert_eq!(ok("-9_1 2 3"), lv(&[]));
    assert_eq!(ok("3_`a`b`c"), sv(&[]));
    assert_eq!(ok("2_`a`b`c"), sv(&["c"]));
    assert_eq!(ok("9223372036854775807_1 2 3"), lv(&[]));
    assert_eq!(ok("-9223372036854775807_1 2 3"), lv(&[]));
}

#[test]
fn drop_from_a_general_list_renormalises() {
    // q 4.1: ,"x" and 1 3
    assert_eq!(ok("2_(1;`a;\"x\")"), cv("x"));
    assert_eq!(ok("(1;2;3)_1"), lv(&[1, 3]));
    assert_eq!(
        ok("(1;`a;\"x\";2.5)_1"),
        list(vec![long(1), Value::Atom(Atom::Character('x')), float(2.5)])
    );
    assert_eq!(ok("0_()"), list(vec![]));
    assert_eq!(ok("2_()"), list(vec![]));
}

#[test]
fn drop_count_must_be_a_non_null_long() {
    // q 4.1: all 'type
    for src in ["0N_1 2 3", "1.5_1 2 3", "\"a\"_1 2 3", "2_1", "1 _ 2"] {
        assert_eq!(err(src), QError::Type, "{src}");
    }
}

#[test]
fn drop_counts_unicode_scalars() {
    // Deviation: q counts bytes; O drops two scalars from "é!" (the issue's second deviation)
    assert_eq!(ok("2_\"é!\""), cv(""));
    assert_eq!(ok("1_\"é!\""), cv("!"));
}

// ---- _ remove item ------------------------------------------------------------------------

#[test]
fn remove_item_at_an_index() {
    assert_eq!(ok("(til 5)_2"), lv(&[0, 1, 3, 4]));
    assert_eq!(ok("1 2 3_0"), lv(&[2, 3]));
    assert_eq!(ok("1 2 3 _ 1"), lv(&[1, 3]));
    assert_eq!(ok("\"abc\"_1"), cv("ac"));
    assert_eq!(ok("100b _ 1"), bv(&[true, false]));
    assert_eq!(ok("`a`b`c _ 1"), sv(&["a", "c"]));
    assert_eq!(ok("(1;2)_0"), lv(&[2]));
}

#[test]
fn remove_item_out_of_range_keeps_the_list() {
    assert_eq!(ok("(til 5)_7"), lv(&[0, 1, 2, 3, 4]));
    assert_eq!(ok("(til 5)_-1"), lv(&[0, 1, 2, 3, 4]));
    assert_eq!(ok("(til 5)_0N"), lv(&[0, 1, 2, 3, 4]));
    assert_eq!(ok("\"abc\"_-1"), cv("abc"));
    assert_eq!(ok("0 2_5"), lv(&[0, 2]));
}

#[test]
fn remove_item_from_a_list_of_vectors() {
    // q 4.1 prints `3 4` for both
    assert_eq!(ok("(1 2;3 4)_0"), list(vec![lv(&[3, 4])]));
    assert_eq!(ok("1_(1 2;3 4)"), list(vec![lv(&[3, 4])]));
}

#[test]
fn remove_item_index_must_be_a_long() {
    // q 4.1: all 'type, including a boolean index
    for src in ["(til 5)_1.5", "(til 5)_`a", "(til 5)_1b", "0 2_`a"] {
        assert_eq!(err(src), QError::Type, "{src}");
    }
}

// ---- _ cut --------------------------------------------------------------------------------

#[test]
fn cut_at_indexes() {
    // q 4.1: 0 2_til 5 is (0 1;2 3 4)
    assert_eq!(ok("0 2_til 5"), list(vec![lv(&[0, 1]), lv(&[2, 3, 4])]));
    assert_eq!(
        ok("0 2 4_til 5"),
        list(vec![lv(&[0, 1]), lv(&[2, 3]), lv(&[4])])
    );
    assert_eq!(ok("0 2_\"abcd\""), list(vec![cv("ab"), cv("cd")]));
    assert_eq!(ok("1 3_\"abcde\""), list(vec![cv("bc"), cv("de")]));
    assert_eq!(
        ok("2 4_`a`b`c`d`e"),
        list(vec![sv(&["c", "d"]), sv(&["e"])])
    );
}

#[test]
fn cut_drops_what_precedes_the_first_index_and_allows_empty_pieces() {
    assert_eq!(ok("1 1_til 5"), list(vec![lv(&[]), lv(&[1, 2, 3, 4])]));
    assert_eq!(ok("0 0_til 5"), list(vec![lv(&[]), lv(&[0, 1, 2, 3, 4])]));
    assert_eq!(ok("0 5_til 5"), list(vec![lv(&[0, 1, 2, 3, 4]), lv(&[])]));
    assert_eq!(ok("3 3_til 5"), list(vec![lv(&[]), lv(&[3, 4])]));
    assert_eq!(ok("(1;2)_(3;4)"), list(vec![lv(&[4]), lv(&[])]));
}

#[test]
fn cut_pieces_of_a_general_list_renormalise() {
    assert_eq!(
        ok("0 2_(1;2;`a;`b)"),
        list(vec![lv(&[1, 2]), sv(&["a", "b"])])
    );
    assert_eq!(
        ok("0 2_(1;`a;\"x\";2.5)"),
        list(vec![
            list(vec![long(1), sym("a")]),
            list(vec![Value::Atom(Atom::Character('x')), float(2.5)]),
        ])
    );
}

#[test]
fn cut_indexes_must_ascend_and_stay_in_range() {
    // q 4.1: all 'domain
    for src in [
        "2 0_til 5",
        "0 9_til 5",
        "2 9_til 5",
        "-1 2_til 5",
        "(til 5)_0 1",
        "0N 1 _ 1 2 3",
        "0 1_()",
        "(til 3)_()",
    ] {
        assert_eq!(err(src), QError::Domain, "{src}");
    }
}

#[test]
fn cut_indexes_must_be_a_long_vector() {
    // q 4.1: all 'type
    for src in [
        "01b_til 5",
        "1.5 2.5_til 5",
        "0 2.0_til 5",
        "\"ab\"_til 5",
        "()_1 2 3",
    ] {
        assert_eq!(err(src), QError::Type, "{src}");
    }
}

#[test]
fn cut_with_no_indexes_is_empty() {
    // q 4.1 prints nothing for (0#0)_1 2 3
    assert_eq!(ok("(0#0)_1 2 3"), list(vec![]));
}

// ---- lexing: a number glued to `_` is the verb --------------------------------------------

#[test]
fn glued_underscore_after_a_number_is_the_drop_verb() {
    // q 4.1: `v:1 2 3; 2_v` is ,3 and both `1_2` and `1_000` are 'type, from the verb
    let mut i = Interpreter::new();
    i.eval_line("v:1 2 3").unwrap();
    assert_eq!(i.eval_line("2_v").unwrap().unwrap(), lv(&[3]));
    assert_eq!(i.eval_line("v _ 1").unwrap().unwrap(), lv(&[1, 3]));
    assert_eq!(err("1_2"), QError::Type);
    assert_eq!(err("1_000"), QError::Type);
    assert_eq!(err("1.5_1 2 3"), QError::Type);
    assert_eq!(ok("1b_1 2 3"), lv(&[2, 3]));
    assert_eq!(ok("1_2 3"), lv(&[3]));
}

#[test]
fn glued_underscore_after_a_name_is_still_part_of_the_name() {
    // q 4.1: `x_1:3; x_1` is 3 and `v:1 2 3; v_1` is the undefined name v_1
    let mut i = Interpreter::new();
    assert_eq!(i.eval_line("x_1:3").unwrap(), None);
    assert_eq!(i.eval_line("x_1").unwrap().unwrap(), long(3));
    i.eval_line("v:1 2 3").unwrap();
    assert_eq!(
        i.eval_line("v_1").unwrap_err(),
        QError::Undefined("v_1".into())
    );
}
