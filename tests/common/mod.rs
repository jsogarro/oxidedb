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

pub const PROMPT: &str = "oxidedb> ";
const DEVIATION_PREFIX: &str = "/ deviation:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptMode {
    Book,
    Corpus,
}

fn is_bare_error(s: &str) -> bool {
    let Some(name) = s.strip_prefix('\'') else {
        return false;
    };
    !name.is_empty() && !name.contains(':') && !name.chars().any(char::is_whitespace)
}

/// Non-deviation corpus rows allow bare `'name` to match `'name` or `'name: <detail>`,
/// while undefined variables (`'name (Undefined variable)`) must be written in full.
fn corpus_error_matches(expected: &str, actual: &str) -> bool {
    actual == expected
        || (is_bare_error(expected)
            && actual
                .strip_prefix(expected)
                .and_then(|rest| rest.strip_prefix(": "))
                .is_some_and(|detail| !detail.is_empty()))
}

fn check_corpus_block(
    file: &str,
    prompt_line: usize,
    input: &str,
    expected: &[(usize, &str)],
    actual: Option<&str>,
    is_deviation: bool,
    problems: &mut Vec<String>,
) {
    let mut cleaned = Vec::with_capacity(expected.len());
    let mut guard_err = false;
    for &(line_no, raw) in expected {
        if raw.ends_with(' ') {
            problems.push(format!(
                "{file}:{line_no}: expected line ends in a space without `¶` guard"
            ));
            guard_err = true;
        } else {
            cleaned.push((line_no, raw.strip_suffix('¶').unwrap_or(raw)));
        }
    }
    if guard_err {
        return;
    }

    let actual_lines: Vec<&str> = match actual {
        Some(s) => s.split('\n').collect(),
        None => Vec::new(),
    };

    let single_non_deviation = !is_deviation && cleaned.len() == 1 && actual_lines.len() == 1;
    for (&(line_no, exp), &act) in cleaned.iter().zip(&actual_lines) {
        let ok = if single_non_deviation {
            corpus_error_matches(exp, act)
        } else {
            exp == act
        };
        if !ok {
            problems.push(format!(
                "{file}:{line_no}: `{input}`\n    expected: {exp:?}\n    actual:   {act:?}"
            ));
        }
    }
    if cleaned.len() > actual_lines.len() {
        let (line_no, exp) = cleaned[actual_lines.len()];
        problems.push(format!(
            "{file}:{line_no}: `{input}`: expected extra line {exp:?} (actual had {} line(s))",
            actual_lines.len()
        ));
    } else if actual_lines.len() > cleaned.len() {
        let act = actual_lines[cleaned.len()];
        problems.push(format!(
            "{file}:{prompt_line}: `{input}`: unexpected extra output line {act:?} (expected {} line(s))",
            cleaned.len()
        ));
    }
}

/// Run one transcript block; returns the number of prompts checked.
pub fn check_transcript(
    file: &str,
    first_line: usize, // 0-based index of the first body line
    body: &[&str],
    mut run: impl FnMut(&str) -> Option<String>,
    mode: TranscriptMode,
    problems: &mut Vec<String>,
) -> usize {
    let mut checked = 0;
    let mut idx = 0;
    let mut deviation: Option<usize> = None;
    while idx < body.len() {
        let (n, line) = (first_line + idx + 1, body[idx]);
        idx += 1;
        if mode == TranscriptMode::Corpus && line.starts_with(DEVIATION_PREFIX) {
            if let Some(prev) = deviation {
                problems.push(format!(
                    "{file}:{n}: `{DEVIATION_PREFIX}` follows another at line {prev} before any prompt"
                ));
            }
            if line[DEVIATION_PREFIX.len()..].trim().is_empty() {
                problems.push(format!(
                    "{file}:{n}: `{DEVIATION_PREFIX}` requires a reason"
                ));
            }
            deviation = Some(n);
            continue;
        }
        if !line.starts_with(PROMPT) {
            if line.contains("oxidedb>") {
                problems.push(format!(
                    "{}:{}: `oxidedb>` not at the start of the line followed by a space: {}",
                    file, n, line
                ));
            } else if !line.trim().is_empty() {
                problems.push(format!(
                    "{}:{}: output with no prompt before it: {}",
                    file, n, line
                ));
            }
            continue;
        }
        let is_deviation = deviation.take().is_some();
        let input = line[PROMPT.len()..].trim();
        if input.is_empty() {
            problems.push(format!("{}:{}: empty prompt in a checked block", file, n));
            continue;
        }
        let mut expected = Vec::new();
        while idx < body.len()
            && !body[idx].contains("oxidedb>")
            && !(mode == TranscriptMode::Corpus && body[idx].starts_with(DEVIATION_PREFIX))
        {
            expected.push((first_line + idx + 1, body[idx]));
            idx += 1;
        }
        let actual = run(input);
        checked += 1;
        match mode {
            TranscriptMode::Book => {
                let expected: String = expected
                    .iter()
                    .map(|(_, l)| *l)
                    .collect::<Vec<_>>()
                    .join("\n");
                let actual = actual.unwrap_or_default();
                if actual != expected.trim_end() {
                    problems.push(format!(
                        "{}:{}: `{}`\n    expected: {}\n    actual:   {}",
                        file, n, input, expected, actual
                    ));
                }
            }
            TranscriptMode::Corpus => {
                check_corpus_block(
                    file,
                    n,
                    input,
                    &expected,
                    actual.as_deref(),
                    is_deviation,
                    problems,
                );
            }
        }
    }
    if let Some(dev_line) = deviation {
        problems.push(format!(
            "{file}:{dev_line}: `{DEVIATION_PREFIX}` has no prompt after it"
        ));
    }
    checked
}
