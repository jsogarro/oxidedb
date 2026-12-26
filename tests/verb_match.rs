//! `x~y`: whole-value match, always one boolean atom.
use oxidedb::language::ast::{Expr, Verb};
use oxidedb::language::lexer::Token;
use oxidedb::{Interpreter, Lexer, Parser};

fn show(src: &str) -> String {
    Interpreter::new()
        .eval_line(src)
        .unwrap_or_else(|e| panic!("{src}: {e}"))
        .expect("a value")
        .to_string()
}

fn check(rows: &[(&str, &str)]) {
    for (src, want) in rows {
        assert_eq!(show(src), *want, "{src}");
    }
}

#[test]
fn tilde_is_one_token_and_parses_to_match() {
    let tokens = Lexer::new("1~2").tokenize().unwrap();
    assert_eq!(tokens[1], Token::Tilde);
    let expr = Parser::new(tokens).parse().unwrap();
    assert!(matches!(
        expr,
        Expr::BinaryOp {
            operator: Verb::Match,
            ..
        }
    ));
}

// Rows verified against q 4.1 (issue #112 verification comment).
#[test]
fn match_is_whole_value_and_type_sensitive() {
    check(&[
        ("1 2 3~1 2 3", "1b"),
        ("1 2 3~1 2", "0b"),
        ("1~1f", "0b"),
        ("(1;2)~1 2", "1b"),
        (r#""a"~enlist "a""#, "0b"),
        ("()~0#0", "0b"),
        ("0N~0N", "1b"),
        ("0n~0n", "1b"),
        ("(1;`a)~(1;`a)", "1b"),
        ("0f~-0f", "1b"),
    ]);
}

// Q for Mortals 3e, Ch 4 §4.2 Match ~.
#[test]
fn q4m_ch4_4_2_match() {
    check(&[
        ("42~40+2", "1b"),
        ("42f~42.0", "1b"),
        ("42~`42", "0b"),
        (r#"`42~"42""#, "0b"),
        ("4 2~2 4", "0b"),
        ("42~(4 2;(1 0))", "0b"),
        ("(4 2)~(4;2*1)", "1b"),
        ("(())~enlist ()", "0b"),
        ("(1; 2 3 4)~(1; (2; 3; 4))", "1b"),
        ("(1 2;3 4)~(1;2 3 4)", "0b"),
        ("42~(42)", "1b"),
    ]);
}

// Deviation: O has no short type suffix, so the book's `42~42h` (q: `0b`) is a parse error.
#[test]
fn q4m_ch4_4_2_short_literal_is_a_parse_error() {
    let err = Interpreter::new().eval_line("42~42h").unwrap_err();
    assert_eq!(err.to_string(), "'parse: invalid literal: 42h...");
}
