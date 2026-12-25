//! q shows the long infinities `i64::MAX` and `-i64::MAX` as `0W` and `-0W`, in atoms and in
//! long vectors; every other long keeps its digits. O has no `0W` literal (the lexer reports it
//! as `nyi`), so the values are built by arithmetic or taken from a literal's digits.

use oxidedb::{Atom, Column, Interpreter};

fn shown(src: &str) -> String {
    Interpreter::new()
        .eval_line(src)
        .unwrap()
        .unwrap()
        .to_string()
}

#[test]
fn the_long_infinities_print_as_0w_and_minus_0w() {
    assert_eq!(shown("9223372036854775807"), "0W");
    assert_eq!(shown("-9223372036854775807"), "-0W");
    assert_eq!(shown("9223372036854775806+1"), "0W");
}

#[test]
fn the_long_infinities_print_inside_vectors() {
    assert_eq!(shown("1 9223372036854775807"), "1 0W");
    assert_eq!(
        shown("-9223372036854775807 5 9223372036854775807"),
        "-0W 5 0W"
    );
    assert_eq!(shown("9223372036854775807 0N"), "0W 0N");
    assert_eq!(shown("enlist 9223372036854775807"), ",0W");
    assert_eq!(shown("enlist -9223372036854775807"), ",-0W");
}

#[test]
fn longs_next_to_the_infinities_keep_their_digits() {
    assert_eq!(shown("9223372036854775806"), "9223372036854775806");
    assert_eq!(shown("-9223372036854775806"), "-9223372036854775806");
    assert_eq!(
        shown("9223372036854775806 9223372036854775807"),
        "9223372036854775806 0W"
    );
}

#[test]
fn atom_and_column_display_agree() {
    assert_eq!(Atom::Integer(i64::MAX).to_string(), "0W");
    assert_eq!(Atom::Integer(-i64::MAX).to_string(), "-0W");
    assert_eq!(
        Column::Long(vec![-i64::MAX, 7, i64::MAX]).to_string(),
        "-0W 7 0W"
    );
}

#[test]
fn the_long_null_is_unchanged() {
    assert_eq!(shown("0N"), "0N");
    assert_eq!(shown("0N 5"), "0N 5");
}
