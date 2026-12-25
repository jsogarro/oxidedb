use oxidedb::{Interpreter, Lexer, Parser};

fn parse(src: &str) -> oxidedb::language::ast::Expr {
    let tokens = Lexer::new(src).tokenize().unwrap();
    Parser::new(tokens).parse().unwrap()
}

#[test]
fn one_expr_evaluates_twice_by_reference() {
    let ast = parse("1 2 3+10");
    let mut interp = Interpreter::new();
    let first = interp.eval(&ast).unwrap();
    let second = interp.eval(&ast).unwrap();
    assert_eq!(first, second);
    assert_eq!(first, Interpreter::new().evaluate(ast).unwrap());
}

#[test]
fn side_effects_run_on_every_evaluation() {
    let ast = parse("x:x+1");
    let mut interp = Interpreter::new();
    interp.eval_line("x:0").unwrap();
    let first = interp.eval(&ast).unwrap();
    let second = interp.eval(&ast).unwrap();
    assert_ne!(first, second);
    assert_eq!(interp.get("x"), Some(&second));
}

#[test]
fn evaluate_wrapper_matches_eval_on_errors() {
    for src in ["y", "1 2+1 2 3", "count"] {
        let ast = parse(src);
        let by_ref = Interpreter::new().eval(&ast).unwrap_err().to_string();
        let by_value = Interpreter::new().evaluate(ast).unwrap_err().to_string();
        assert_eq!(by_ref, by_value, "{src}");
    }
}

#[test]
fn sequence_and_index_assignment_by_reference() {
    let ast = parse("v:1 2 3;v[1]:20;v");
    let mut interp = Interpreter::new();
    let first = interp.eval(&ast).unwrap();
    assert_eq!(first, interp.eval(&ast).unwrap());
    assert_eq!(first, Interpreter::new().evaluate(ast).unwrap());
}
