//! Monadic list keywords `first last reverse where null not raze`, and `til` on a boolean.
//! Every pinned q result was run in q 4.1; a `Deliberate deviation` comment marks each place
//! where O differs from q.
use oxidedb::language::builtins::call;
use oxidedb::types::column::{Column, MAX_ELEMS};
use oxidedb::{Interpreter, QError, Value};
use proptest::prelude::*;
use std::rc::Rc;

fn eval(src: &str) -> Result<Value, QError> {
    Interpreter::new()
        .eval_line(src)
        .map(|v| v.expect("a value"))
}

fn show(src: &str) -> String {
    eval(src)
        .unwrap_or_else(|e| panic!("{src}: {e}"))
        .to_string()
}

fn err(src: &str) -> QError {
    eval(src).expect_err(src)
}

// ---- first / last ----

#[test]
fn first_last_of_vectors_and_atoms() {
    assert_eq!(show("first 1 2 3"), "1");
    assert_eq!(show("last 1 2 3"), "3");
    assert_eq!(show("first 5"), "5");
    assert_eq!(show("last 5"), "5");
    assert_eq!(show("first (1 2;3)"), "1 2");
    assert_eq!(show("last (1 2;3)"), "3");
}

#[test]
fn first_last_of_an_empty_vector_is_the_typed_null() {
    assert_eq!(show("first 0#0"), "0N");
    assert_eq!(show("last 0#0"), "0N");
    assert_eq!(show("first 0#0b"), "0b");
    assert_eq!(show("first 0n"), "0n");
    assert_eq!(show("last 0#`a"), "`");
    assert_eq!(show("last 0#\" \""), "\" \"");
}

#[test]
fn first_last_of_an_empty_general_list_is_nyi() {
    // Deliberate deviation: q gives `::`; O has no generic null yet.
    assert!(matches!(err("first ()"), QError::Nyi(_)));
    assert!(matches!(err("last ()"), QError::Nyi(_)));
}

#[test]
fn first_last_book_examples() {
    // Q for Mortals 3e, Ch 3 §3.1.2 (count, first and last)
    assert_eq!(show("first (1; 2; 3)"), "1");
    assert_eq!(show("last (1; 2; 3)"), "3");
}

// ---- where ----

#[test]
fn where_of_booleans_and_counts() {
    assert_eq!(show("where 101b"), "0 2");
    assert_eq!(show("where 2 0 1"), "0 0 2");
    assert_eq!(show("where 0#0b"), "`long$()");
    assert_eq!(show("where 000b"), "`long$()");
    assert_eq!(show("where ()"), "`long$()");
    assert_eq!(eval("where 2 0 1").unwrap().type_code(), 7);
}

#[test]
fn where_rejects_other_shapes_and_negative_counts() {
    assert_eq!(err("where 1b"), QError::Type);
    assert_eq!(err("where 1.5 2"), QError::Type);
    assert_eq!(err("where \"ab\""), QError::Type);
    assert_eq!(err("where (1 0b;1b)"), QError::Type);
    // q 4.1 reports a negative count (and the long null) as 'limit
    assert!(matches!(err("where -1 2"), QError::Limit(_)));
    assert!(matches!(err("where 0N 1"), QError::Limit(_)));
}

#[test]
fn where_total_is_checked_before_allocating() {
    assert_eq!(show("count where 2#5000000"), MAX_ELEMS.to_string());
    // Deliberate deviation: q 4.1 gives 'limit for `where 3#1000000000000`; O gives 'domain at
    // the element cap, like every other operation that sizes a result.
    assert_eq!(err("where 5000000 5000001"), QError::Domain);
    assert_eq!(err("where 3#1000000000000"), QError::Domain);
    assert_eq!(err("where 2#9223372036854775807"), QError::Domain);
}

#[test]
fn where_book_example() {
    // Q for Mortals 3e, Ch 3 §3.12.3 (where)
    assert_eq!(show("where 101010b"), "0 2 4");
}

// ---- reverse ----

#[test]
fn reverse_vectors_atoms_and_lists() {
    assert_eq!(show("reverse 1 2 3"), "3 2 1");
    assert_eq!(show("reverse 100b"), "001b");
    assert_eq!(show("reverse 1 2.5 3f"), "3 2.5 1");
    assert_eq!(show("reverse `a`b`c"), "`c`b`a");
    assert_eq!(show("reverse \"abc\""), "\"cba\"");
    assert_eq!(show("reverse 5"), "5");
    assert_eq!(show("reverse 0#0"), "`long$()");
    assert_eq!(show("reverse ()"), "");
    assert_eq!(show("reverse (1 2;`a)"), "`a\n1 2");
}

#[test]
fn reverse_strings_reverses_scalars_not_bytes() {
    // Deliberate deviation: chars are Unicode scalars, so a multi-byte char stays whole.
    assert_eq!(
        eval("reverse \"aéb\""),
        Ok(Value::Vector(Rc::new(Column::Char(vec!['b', 'é', 'a']))))
    );
}

#[test]
fn reverse_book_examples() {
    // Q for Mortals 3e, Ch 6 §6.7.1 (Unary each)
    assert_eq!(show("reverse \"live\""), "\"evil\"");
    assert_eq!(
        show("reverse (\"life\"; \"the\"; \"universe\"; \"and\"; \"everything\")"),
        "\"everything\"\n\"and\"\n\"universe\"\n\"the\"\n\"life\""
    );
}

// ---- null ----

#[test]
fn null_is_atomic() {
    assert_eq!(show("null 1 0N 3"), "010b");
    assert_eq!(show("null \" \""), "1b");
    assert_eq!(show("null 42"), "0b");
    assert_eq!(show("null 0n"), "1b");
    assert_eq!(show("null `a`"), "01b");
    assert_eq!(show("null 0#0"), "`boolean$()");
    assert_eq!(show("null (1 0N;2)"), "01b\n0b");
    assert_eq!(show("null ()"), "");
}

#[test]
fn null_book_examples() {
    // Q for Mortals 3e, Ch 2 §2.7.4 (Testing for null)
    assert_eq!(show("null 42"), "0b");
    assert_eq!(show("null `"), "1b");
    assert_eq!(show("null \" \""), "1b");
    assert_eq!(show("null \"\""), "`boolean$()");
}

// ---- not ----

#[test]
fn not_is_zero_test() {
    assert_eq!(show("not 5"), "0b");
    assert_eq!(show("not 0 1 2"), "100b");
    assert_eq!(show("not 0#0"), "`boolean$()");
    assert_eq!(show("not (1;0 2)"), "0b\n10b");
    assert_eq!(show("not ()"), "");
}

#[test]
fn not_on_symbols_is_nyi_as_in_q() {
    assert!(matches!(err("not `a"), QError::Nyi(_)));
    assert_eq!(err("not 0#`"), QError::Type);
    assert_eq!(err("not `a`b"), QError::Type);
    assert_eq!(err("not (1;`a`b)"), QError::Type);
    assert_eq!(show("null 0#`"), "`boolean$()");
    assert_eq!(show("null `a`"), "01b");
}

#[test]
fn not_book_examples() {
    // Q for Mortals 3e, Ch 4 §4.3.2 (Not zero)
    assert_eq!(show("not 0b"), "1b");
    assert_eq!(show("not 1b"), "0b");
    assert_eq!(show("not 42"), "0b");
    assert_eq!(show("not 0"), "1b");
    assert_eq!(show("not 98.6"), "0b");
    assert_eq!(show("not \"*\""), "0b");
    assert_eq!(show("not \" \""), "0b");
    // Deliberate deviation: O has no byte type, so `not 0xff` is a parse error (q: `0b`).
    assert!(matches!(err("not 0xff"), QError::Parse(_)));
}

// ---- raze ----

#[test]
fn raze_joins_one_level() {
    assert_eq!(show("raze (1 2;3 4)"), "1 2 3 4");
    assert_eq!(show("raze (1 2;`a)"), "1\n2\n`a");
    assert_eq!(show("raze (1 2;3 4.0)"), "1\n2\n3f\n4f");
    assert_eq!(show("raze (\"ab\";\"cd\")"), "\"abcd\"");
    assert_eq!(show("raze (\"ab\";`c)"), "\"a\"\n\"b\"\n`c");
    assert_eq!(show("raze ((1 2;3);4)"), "1 2\n3\n4");
    assert_eq!(show("raze enlist 1 2"), "1 2");
    assert_eq!(show("raze (1;2)"), "1 2");
    assert_eq!(show("raze ()"), "");
    assert_eq!(show("raze (();())"), "");
}

#[test]
fn raze_of_a_vector_or_atom_is_a_vector() {
    assert_eq!(show("raze 1 2"), "1 2");
    assert_eq!(show("raze 5"), ",5");
}

#[test]
fn raze_of_empty_typed_vectors_keeps_first_vector_type() {
    for src in [
        "(raze enlist 0#0)~0#0",
        "(raze (0#0;0#0))~0#0",
        "(raze (0#0;0#0f))~0#0",
        "(raze (0#0f;0#0))~0#0f",
        "(raze (0#0b;0#0))~0#0b",
        "(raze (0#`;0#`))~0#`",
        "(raze (\"\";\"\"))~\"\"",
        "(raze (\"\";0#0))~\"\"",
        "(raze (0#0;()))~0#0",
        "(raze (();0#0))~0#0",
        "(raze (();0#0f))~0#0f",
        "(raze (0#0;();0#0f))~0#0",
        "(raze ())~()",
        "(raze enlist ())~()",
        "(raze (();()))~()",
        "(raze (0#0;1#0f))~1#0f",
        "(raze (0#0f;1 2))~1 2",
        "(raze (();0#0;1#0f))~1#0f",
    ] {
        assert_eq!(show(src), "1b", "{src}");
    }
}

#[test]
fn raze_book_example() {
    // Q for Mortals 3e, Ch 6 §6.7.6 (Over for accumulation)
    assert_eq!(
        show("raze ((1 2 3; 4 5); (100 200; 300 400 500))"),
        "1 2 3\n4 5\n100 200\n300 400 500"
    );
}

// ---- til on a boolean ----

#[test]
fn til_accepts_booleans() {
    assert_eq!(show("til 1b"), ",0");
    assert_eq!(show("til 0b"), "`long$()");
    assert_eq!(eval("til 1b").unwrap().type_code(), 7);
    // Deliberate deviation, now closed: the right operand of `>` is evaluated first, so this is
    // `til (4>2)`, which q also reads as `til 1b`.
    assert_eq!(show("count til 4 > 2"), "1");
}

#[test]
fn til_book_examples() {
    // Q for Mortals 3e, Ch 3 §3.12.1 (til)
    assert_eq!(show("til 10"), "0 1 2 3 4 5 6 7 8 9");
    assert_eq!(show("1+til 10"), "1 2 3 4 5 6 7 8 9 10");
    assert_eq!(show("-5+4*til 3"), "-5 -1 3");
}

// ---- registry ----

#[test]
fn keywords_check_arity() {
    for name in ["first", "last", "reverse", "where", "null", "not", "raze"] {
        assert_eq!(call(name, &[]), Err(QError::Rank), "{name}[]");
    }
}

proptest! {
    #[test]
    fn reverse_twice_is_identity(xs in proptest::collection::vec(any::<i64>(), 0..50)) {
        let v = Value::Vector(Rc::new(Column::Long(xs)));
        let once = call("reverse", std::slice::from_ref(&v)).unwrap();
        prop_assert_eq!(call("reverse", &[once]).unwrap(), v);
    }

    #[test]
    fn where_of_booleans_lists_the_set_positions(bs in proptest::collection::vec(any::<bool>(), 0..50)) {
        let want: Vec<i64> = bs.iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i as i64).collect();
        let got = call("where", &[Value::Vector(Rc::new(Column::Bool(bs)))]).unwrap();
        prop_assert_eq!(got, Value::Vector(Rc::new(Column::Long(want))));
    }
}
