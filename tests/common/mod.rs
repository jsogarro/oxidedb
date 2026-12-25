//! Line runner and table checks shared by the integration tests. Each test crate uses a subset.
#![allow(dead_code)]

use oxidedb::{Interpreter, QError, Value};

/// The display of `src`'s result, empty for no value, or the error text.
pub fn run(src: &str) -> String {
    match Interpreter::new().eval_line(src) {
        Ok(Some(v)) => v.to_string(),
        Ok(None) => String::new(),
        Err(e) => e.to_string(),
    }
}

pub fn check(rows: &[(&str, &str)]) {
    for (src, want) in rows {
        assert_eq!(run(src), *want, "{src}");
    }
}

/// Shape-exact comparison through `~`, for results (empty vectors, mixed lists) whose display
/// is not what the test is about.
pub fn matches(rows: &[&str]) {
    for src in rows {
        assert_eq!(run(src), "1b", "{src}");
    }
}

/// Evaluate lines in one session; the last result.
pub fn session(lines: &[&str]) -> Result<Value, QError> {
    let mut i = Interpreter::new();
    let mut last = None;
    for l in lines {
        last = i.eval_line(l)?;
    }
    Ok(last.expect("a value"))
}

pub fn show(lines: &[&str]) -> String {
    session(lines)
        .unwrap_or_else(|e| panic!("{lines:?}: {e}"))
        .to_string()
}

pub fn err(lines: &[&str]) -> QError {
    session(lines).expect_err(&format!("{lines:?}"))
}
