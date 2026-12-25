//! Tokens and parsing for `| & ~ ^ ? _`; the kernels of all but `~` stay `'nyi: <verb>`.
use oxidedb::language::ast::{Expr, Verb};
use oxidedb::language::lexer::Token;
use oxidedb::{Interpreter, Lexer, Parser, QError};

fn lex(src: &str) -> Vec<Token> {
    let mut tokens = Lexer::new(src).tokenize().unwrap();
    assert_eq!(tokens.pop(), Some(Token::Eof));
    tokens
}

fn eval_err(src: &str) -> QError {
    Interpreter::new().eval_line(src).expect_err(src)
}

const NEW: [(&str, Token, Verb); 5] = [
    ("|", Token::Pipe, Verb::Or),
    ("&", Token::Ampersand, Verb::And),
    ("^", Token::Caret, Verb::Fill),
    ("?", Token::Question, Verb::Find),
    ("_", Token::Underscore, Verb::Drop),
];

#[test]
fn each_verb_is_one_token_in_source_form() {
    for (src, token, _) in NEW {
        assert_eq!(lex(src), vec![token.clone()], "{src}");
        assert_eq!(token.to_string(), src);
        // `1_2` is an invalid literal, tested below
        let glued = if src == "_" {
            "1 _2"
        } else {
            &format!("1{src}2")
        };
        assert_eq!(
            lex(glued),
            vec![Token::Integer(1), token.clone(), Token::Integer(2)],
            "{glued}"
        );
    }
}

#[test]
fn spaced_underscore_is_a_verb_between_names_and_numbers() {
    let x = || Token::Symbol("x".into());
    assert_eq!(
        lex("x _ 1"),
        vec![x(), Token::Underscore, Token::Integer(1)]
    );
    assert_eq!(
        lex("2 _ x"),
        vec![Token::Integer(2), Token::Underscore, x()]
    );
    assert_eq!(lex("_x"), vec![Token::Underscore, x()]);
    assert_eq!(lex("x _"), vec![x(), Token::Underscore]);
}

#[test]
fn glued_underscore_still_continues_a_name() {
    for name in ["x_1", "a_b", "a__", "a_", "A_B_c9"] {
        assert_eq!(lex(name), vec![Token::Symbol(name.into())], "{name}");
    }
    let mut i = Interpreter::new();
    assert_eq!(i.eval_line("x_1:3").unwrap(), None);
    assert_eq!(i.eval_line("x_1").unwrap().unwrap().to_string(), "3");
}

#[test]
fn a_number_glued_to_an_underscore_is_still_an_invalid_literal() {
    for (src, shown) in [("1_000", "1_"), ("1_2", "1_"), ("2_v", "2_")] {
        assert_eq!(
            Lexer::new(src).tokenize().unwrap_err(),
            QError::parse(format!("invalid literal: {shown}...")),
            "{src}"
        );
    }
}

#[test]
fn each_verb_parses_to_its_own_dyadic_verb() {
    for (src, _, verb) in NEW {
        let tokens = Lexer::new(&format!("1 {src} 2")).tokenize().unwrap();
        let expr = Parser::new(tokens).parse().unwrap();
        assert!(
            matches!(expr, Expr::BinaryOp { operator, .. } if operator == verb),
            "{src}"
        );
        assert_eq!(verb.symbol(), src);
    }
}

#[test]
fn each_dyad_is_nyi_with_its_own_message() {
    // `|`, `&` and `?` have kernels (tests/verbs_minmax.rs, tests/set_ops.rs)
    for (src, _, _) in NEW
        .into_iter()
        .filter(|(_, _, v)| !matches!(v, Verb::Or | Verb::And | Verb::Find))
    {
        let mut forms = vec![format!("1 {src} 2"), format!("1 2 {src} 3 4")];
        if src != "_" {
            // a glued `_` after a number is an invalid literal, tested above
            forms.push(format!("1{src}2"));
        }
        for expr in forms {
            assert_eq!(eval_err(&expr), QError::Nyi(src.into()), "{expr}");
        }
        assert_eq!(
            eval_err(&format!("1 {src} 2")).to_string(),
            format!("'nyi: {src}")
        );
    }
}

#[test]
fn each_verb_in_a_chain_follows_right_to_left() {
    // the right operand is evaluated first, so its nyi surfaces first
    assert_eq!(eval_err("1 ? 2 ^ 3"), QError::Nyi("^".into()));
    assert_eq!(eval_err("1 _ 2 ^ 3"), QError::Nyi("^".into()));
    assert_eq!(eval_err("(1 ^ 2) + 3"), QError::Nyi("^".into()));
}

#[test]
fn a_verb_where_a_noun_is_expected_is_nyi() {
    for (src, _, _) in NEW {
        assert_eq!(eval_err(src), QError::Nyi(src.into()), "{src}");
        assert_eq!(
            eval_err(&format!("{src}1")),
            QError::Nyi(src.into()),
            "{src}1"
        );
        assert_eq!(
            eval_err(&format!("(1+{src}")),
            QError::Nyi(src.into()),
            "(1+{src}"
        );
    }
}

#[test]
fn drop_verb_with_names_is_nyi() {
    // q 4.1: `v:1 2 3; v _ 1` is `1 3` and `2 _ v` is `,3`; O only tokenises the verb.
    let mut i = Interpreter::new();
    i.eval_line("v:1 2 3").unwrap();
    assert_eq!(i.eval_line("v _ 1").unwrap_err(), QError::Nyi("_".into()));
    assert_eq!(i.eval_line("2 _ v").unwrap_err(), QError::Nyi("_".into()));
}

#[test]
fn leading_underscore_before_a_name_is_an_error() {
    // q 4.1: `_x:3` is `'_`; O reads a drop verb with nothing on its left.
    assert_eq!(eval_err("_x:3"), QError::Nyi("_".into()));
    assert_eq!(eval_err("_a:1").to_string(), "'nyi: _");
}

#[test]
fn comments_and_adverbs_are_unchanged() {
    assert_eq!(lex("1 / c | & ~"), vec![Token::Integer(1)]);
    assert_eq!(lex("|/"), vec![Token::Pipe, Token::Over]);
    assert_eq!(lex("&\\"), vec![Token::Ampersand, Token::Scan]);
    assert_eq!(lex("~':"), vec![Token::Tilde, Token::EachPrior]);
}
