//! `string`, `` `$"str" `` and the casts `` `long$ `` `` `float$ `` `` `boolean$ `` (issue #117).
//! Every expected value is a row of the issue or of its verification comment, or was run in
//! q 4.1; where O differs from q on purpose the test says so.

use oxidedb::types::atom::Atom;
use oxidedb::types::column::MAX_ELEMS;
use oxidedb::types::sym::Sym;
use oxidedb::types::value::Value;
use oxidedb::{Interpreter, QError};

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

#[test]
fn string_of_atoms() {
    check(&[
        ("string 12", "\"12\""),
        ("string 1", ",\"1\""),
        ("string `abc", "\"abc\""),
        ("string -5", "\"-5\""),
        ("string 1b", ",\"1\""),
        ("string 3.14", "\"3.14\""),
        ("string \"a\"", ",\"a\""),
        // the long and float nulls and infinities
        ("string 0N", "\"\""),
        ("string 0n", "\"\""),
        // O has no `0W` literal yet, so the long infinities come from a cast
        ("string `long$0w", "\"0W\""),
        ("string `long$-0w", "\"-0W\""),
        ("string 0w", "\"0w\""),
        ("string -0w", "\"-0w\""),
        ("string `", "\"\""),
        // seven significant digits, as the console prints floats
        ("string 123456789.123", "\"1.234568e+08\""),
    ]);
}

#[test]
fn string_of_a_vector_is_a_list_of_strings() {
    check(&[
        ("string 1 2", ",\"1\"\n,\"2\""),
        ("string 1b,0b", ",\"1\"\n,\"0\""),
        ("string `ab`c", "\"ab\"\n,\"c\""),
        ("string 0N 1", "\"\"\n,\"1\""),
        ("string 0n 1.5", "\"\"\n\"1.5\""),
        ("string (1;2.5;\"a\")", ",\"1\"\n\"2.5\"\n,\"a\""),
        ("count string 1 2 3", "3"),
    ]);
}

#[test]
fn string_of_nothing_is_the_empty_list() {
    for src in ["(string ())~()", "(string 0#0)~()", "(string 0#`)~()"] {
        assert_eq!(run(src), "1b", "{src}");
    }
    assert_eq!(run("count string 0#0"), "0");
}

#[test]
fn string_of_a_big_vector_hits_the_list_cap() {
    // the result is a general list of a million items, past `MAX_LOGICAL_ITEMS`
    assert!(run("string til 1000001").starts_with("'limit"));
}

#[test]
fn string_of_a_symbol_atom_obeys_max_elems() {
    let mut i = Interpreter::new();
    let over = Value::Atom(Atom::Symbol(Sym::intern(&"x".repeat(MAX_ELEMS + 1))));
    i.set("over", over);
    assert_eq!(i.eval_line("count string over"), Err(QError::Domain));

    let at_cap = Value::Atom(Atom::Symbol(Sym::intern(&"x".repeat(MAX_ELEMS))));
    i.set("at_cap", at_cap);
    assert_eq!(
        i.eval_line("count string at_cap"),
        Ok(Some(Value::Atom(Atom::Integer(MAX_ELEMS as i64))))
    );
}

#[test]
fn symbol_from_string() {
    check(&[
        ("`$\"a\"", "`a"),
        ("`$(\"ab\";\"c\")", "`ab`c"),
        ("`$\"\"", "`"),
        ("`$()", "`symbol$()"),
        ("`$(\"a\";(\"b\";\"c\"))", "`a`bc"),
        ("`$(\"ab\";(\"cd\";\"ef\"))", "`ab\n`cd`ef"),
        ("(`$(\"ab\";(\"cd\";\"ef\")))~(`ab;`cd`ef)", "1b"),
        ("`$((\"ab\";\"cd\");(\"ef\";\"gh\"))", "ab cd\nef gh"),
        (
            "(`$((\"ab\";\"cd\");(\"ef\";\"gh\")))~(`ab`cd;`ef`gh)",
            "1b",
        ),
        ("`$1", "'type"),
        ("`$1 2", "'type"),
        ("`$`a", "'type"),
        ("`$(1;2)", "'type"),
        ("`$(\"a\";1)", "'type"),
        ("`$(\"ab\";(\"cd\";1))", "'type"),
    ]);
}

#[test]
fn casts_widen_and_narrow() {
    check(&[
        ("`float$1 2", "1 2f"),
        ("`float$1.5", "1.5"),
        ("`float$1b", "1f"),
        ("`float$101b", "1 0 1f"),
        ("`long$1.5 2.5", "2 3"),
        ("`long$1b", "1"),
        ("`long$101b", "1 0 1"),
        ("`long$5", "5"),
        ("`long$1 2", "1 2"),
        ("`boolean$0 1 2", "011b"),
        ("`boolean$1b", "1b"),
        ("`boolean$1.5 0", "10b"),
        // a cast is atomic over general lists
        ("`long$(1.5;2 3.5)", "2\n2 4"),
        ("`float$(1b;2)", "1 2f"),
        ("`boolean$(1;2.5;0)", "110b"),
    ]);
}

#[test]
fn long_cast_rounds_half_away_from_zero() {
    check(&[
        ("`long$-2.5", "-3"),
        ("`long$-1.5", "-2"),
        ("`long$0.5", "1"),
    ]);
}

#[test]
fn casts_keep_nulls_and_infinities() {
    check(&[
        ("`long$0n", "0N"),
        ("`long$0w", "0W"),
        ("`long$-0w", "-0W"),
        ("`long$1.5 0n", "2 0N"),
        ("`float$0N 1", "0n 1"),
        // q has no boolean null: a null is non-zero
        ("`boolean$0n", "1b"),
        ("`boolean$0N", "1b"),
    ]);
}

#[test]
fn long_cast_saturates_out_of_range_floats() {
    check(&[("`long$1e30", "0W"), ("`long$-1e30", "-0W")]);
}

#[test]
fn casts_of_nothing_keep_the_target_type() {
    check(&[
        ("`long$()", "`long$()"),
        ("`float$()", "`float$()"),
        ("`boolean$()", "`boolean$()"),
        ("`long$0#0b", "`long$()"),
        ("`float$0#0b", "`float$()"),
    ]);
}

#[test]
fn dollar_needs_a_cast_target_on_the_left() {
    check(&[
        ("$1", "'$"),
        ("$\"a\"", "'$"),
        ("$", "'nyi: $"),
        ("($)", "'nyi: $"),
        ("$;1", "'nyi: $"),
        ("count[$]", "'nyi: $"),
        ("1$2", "'type"),
        ("1.5$2", "'type"),
        ("(1;2)$3", "'type"),
        ("\"ab\"$1", "'type"),
    ]);
}

/// Deviations: q casts these, O has no such cast yet.
#[test]
fn other_casts_are_nyi() {
    check(&[
        // q: `'a` (an enumeration)
        ("`a$1", "'nyi: cast"),
        ("`short$1", "'nyi: cast"),
        ("\"j\"$1", "'nyi: cast"),
        ("\"J\"$\"42\"", "'nyi: cast"),
        // q: 'type, the book's warning in Ch 7 §7.3.2
        ("`symbol$\"abc\"", "'nyi: cast"),
        // q: 97 and 'type
        ("`long$\"a\"", "'nyi: cast"),
        ("`long$`a", "'nyi: cast"),
        // q: the conditional $[c;t;f]
        ("$[1;2;3]", "'nyi: $"),
    ]);
}

/// Q for Mortals 3e (code.kx.com/q4m3), run in q 4.1.
mod book {
    use super::check;

    // Ch 7 §7.3.1 Data to strings
    #[test]
    fn data_to_strings() {
        check(&[
            ("string 42", "\"42\""),
            ("string 4", ",\"4\""),
            ("a:2.0; string a", ",\"2\""),
            ("string 1 2 3", ",\"1\"\n,\"2\"\n,\"3\""),
            (
                "string \"string\"",
                ",\"s\"\n,\"t\"\n,\"r\"\n,\"i\"\n,\"n\"\n,\"g\"",
            ),
            (
                "string (1 2 3; 10 20 30)",
                ",\"1\" ,\"2\" ,\"3\"\n\"10\" \"20\" \"30\"",
            ),
        ]);
    }

    // Ch 7 §7.3.1: the book writes `string 42i`; O has no `i` suffix.
    #[test]
    fn string_of_an_int_literal_is_a_parse_error() {
        assert!(super::run("string 42i").starts_with("'parse"));
    }

    // Ch 7 §7.3.2 Creating symbols from strings
    #[test]
    fn symbols_from_strings() {
        check(&[
            ("`$\"abc\"", "`abc"),
            ("`$\"Hello World\"", "`Hello World"),
            (
                "`$(\"Life\";\"the\";\"Universe\";\"and\";\"Everything\")",
                "`Life`the`Universe`and`Everything",
            ),
            // the warning box: `symbol$ on a string is an error in q ('type); O: 'nyi
            ("`symbol$\"abc\"", "'nyi: cast"),
        ]);
    }

    // Ch 7 §7.2.1 Casts that widen
    #[test]
    fn casts_that_widen() {
        check(&[("`float$42", "42f")]);
    }

    // Ch 7 §7.2.1 writes `long$42i`: O has no `i` suffix, so it is a parse error.
    #[test]
    fn long_of_an_int_literal_is_a_parse_error() {
        assert!(super::run("`long$42i").starts_with("'parse"));
    }

    // Ch 7 §7.2.3 Casts that narrow
    #[test]
    fn casts_that_narrow() {
        check(&[
            ("`long$12.345", "12"),
            ("`boolean$0", "0b"),
            ("`boolean$0.0", "0b"),
            ("`boolean$123", "1b"),
            ("`boolean$-12.345", "1b"),
        ]);
    }

    // Ch 7 §7.2.6 Cast is atomic: the book casts `(42j;42i;42j)`; O has no `j`/`i` suffixes,
    // so the longs are plain.
    #[test]
    fn cast_is_atomic() {
        check(&[("`float$(42;42;42)", "42 42 42f")]);
    }
}
