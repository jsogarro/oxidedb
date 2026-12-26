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

/// Whether `src` evaluates to an empty general list `()`.
pub fn is_empty_list(src: &str) -> bool {
    matches!(
        Interpreter::new().eval_line(src),
        Ok(Some(Value::List(items))) if items.is_empty()
    )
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

/// A temporary `.o` script removed on drop so a failed assertion leaves nothing behind.
pub struct TempScript(pub std::path::PathBuf);

impl TempScript {
    pub fn new(name: &str, bytes: impl AsRef<[u8]>) -> Self {
        let path = std::env::temp_dir().join(format!("oxidedb_{name}_{}.o", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        Self(path)
    }

    pub fn run(name: &str, bytes: impl AsRef<[u8]>) -> std::process::Output {
        let script = Self::new(name, bytes);
        std::process::Command::new(env!("CARGO_BIN_EXE_oxidedb"))
            .arg(&script.0)
            .output()
            .unwrap()
    }
}

impl Drop for TempScript {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
