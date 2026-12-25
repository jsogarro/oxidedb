//! A top-level assignment prints nothing, as in q, but the expression still has a value, so
//! `y:x:3` and `1+x:5` work. Every console case was run in q 4.1.

use oxidedb::repl::Repl;
use std::process::Command;

fn repl_lines(lines: &[&str]) -> Vec<Option<String>> {
    let mut repl = Repl::new();
    lines.iter().map(|l| repl.eval_line(l).unwrap()).collect()
}

fn some(s: &str) -> Option<String> {
    Some(s.to_string())
}

#[test]
fn assignment_prints_nothing_but_still_assigns() {
    assert_eq!(repl_lines(&["x:5", "x"]), [None, some("5")]);
    assert_eq!(repl_lines(&["x:5 6", "x"]), [None, some("5 6")]);
    assert_eq!(repl_lines(&["x:5 / c", "x"]), [None, some("5")]);
}

#[test]
fn chained_assignment_binds_both_names() {
    assert_eq!(
        repl_lines(&["y:x:3", "y", "x"]),
        [None, some("3"), some("3")]
    );
    assert_eq!(repl_lines(&["x:y:z:1", "z"]), [None, some("1")]);
}

#[test]
fn a_line_of_statements_ending_in_an_assignment_prints_nothing() {
    assert_eq!(repl_lines(&["x:5;y:6", "x+y"]), [None, some("11")]);
    assert_eq!(repl_lines(&["1;x:5", "x"]), [None, some("5")]);
    assert_eq!(repl_lines(&["x:5;x:6", "x"]), [None, some("6")]);
    assert_eq!(repl_lines(&["x:5;y:6;x+y"]), [some("11")]);
}

#[test]
fn index_assignment_prints_nothing() {
    assert_eq!(
        repl_lines(&["v:1 2 3", "v[0]:9", "v"]),
        [None, None, some("9 2 3")]
    );
    assert_eq!(
        repl_lines(&["v:1 2 3", "v[0 1]:7 8", "v"]),
        [None, None, some("7 8 3")]
    );
    assert_eq!(
        repl_lines(&["v:1 2 3", "v[]:4", "v"]),
        [None, None, some("4 4 4")]
    );
}

#[test]
fn a_parenthesised_assignment_prints_nothing() {
    assert_eq!(repl_lines(&["(x:5)", "x"]), [None, some("5")]);
    assert_eq!(
        repl_lines(&["v:1 2 3", "(v[0]:9)", "v"]),
        [None, None, some("9 2 3")]
    );
}

#[test]
fn an_assignment_inside_a_larger_expression_still_prints() {
    assert_eq!(repl_lines(&["1+x:5", "x"]), [some("6"), some("5")]);
    assert_eq!(repl_lines(&["neg x:5"]), [some("-5")]);
    assert_eq!(repl_lines(&["count x:1 2 3"]), [some("3")]);
    assert_eq!(repl_lines(&["v:1 2 3", "1+v[0]:9"]), [None, some("10")]);
    assert_eq!(repl_lines(&["x:5;1+x:6"]), [some("7")]);
}

#[test]
fn a_list_holding_an_assignment_still_prints() {
    assert_eq!(repl_lines(&["(x:5;3)"]), [some("5 3")]);
    assert_eq!(repl_lines(&["(1;x:5)"]), [some("1 5")]);
}

#[test]
fn file_mode_prints_nothing_for_assignments() {
    let path = std::env::temp_dir().join(format!("asg_silent_{}.o", std::process::id()));
    std::fs::write(
        &path,
        "x:5\ny:x:3\nx\ny\nv:1 2 3\nv[0]:9\nv\n(x:7)\n1+x:5\nx:1;y:2\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_oxidedb"))
        .arg(&path)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(out.status.success(), "{:?}", out.status);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "3\n3\n9 2 3\n6\n");
}
