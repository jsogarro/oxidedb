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

const PROMPT: &str = "oxidedb> ";
const DEVIATION_PREFIX: &str = "/ deviation:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptMode {
    Book,
    Corpus,
}

fn is_console_only_command(input: &str) -> bool {
    input == "exit"
        || input == "quit"
        || input
            .strip_prefix("\\\\")
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

fn is_bare_error(s: &str) -> bool {
    let Some(name) = s.strip_prefix('\'') else {
        return false;
    };
    !name.is_empty() && !name.contains(':') && !name.chars().any(char::is_whitespace)
}

/// Non-deviation corpus rows allow bare `'name` to match `'name: <detail>`,
/// while undefined variables (`'name (Undefined variable)`) must be written in full.
fn corpus_error_matches(expected: &str, actual: &str) -> bool {
    is_bare_error(expected)
        && actual
            .strip_prefix(expected)
            .and_then(|rest| rest.strip_prefix(": "))
            .is_some_and(|detail| !detail.trim().is_empty())
}

fn check_book_block(
    file: &str,
    prompt_line: usize,
    input: &str,
    expected: &[(usize, &str)],
    actual: Option<&str>,
    problems: &mut Vec<String>,
) {
    let expected: String = expected
        .iter()
        .map(|(_, l)| *l)
        .collect::<Vec<_>>()
        .join("\n");
    let actual = actual.unwrap_or_default();
    if actual != expected.trim_end() {
        problems.push(format!(
            "{file}:{prompt_line}: `{input}`\n    expected: {expected}\n    actual:   {actual}"
        ));
    }
}

fn check_corpus_block(
    file: &str,
    prompt_line: usize,
    input: &str,
    expected: &[(usize, &str)],
    actual: Option<&str>,
    allow_bare_error: bool,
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
        } else if let Some(before) = raw.strip_suffix('¶') {
            if before.ends_with([' ', '¶']) {
                cleaned.push((line_no, before));
            } else {
                problems.push(format!(
                    "{file}:{line_no}: `¶` guard requires a preceding space or `¶`"
                ));
                guard_err = true;
            }
        } else {
            cleaned.push((line_no, raw));
        }
    }
    if guard_err {
        return;
    }

    let actual_lines: Vec<&str> = match actual {
        Some(s) => s.split('\n').collect(),
        None => Vec::new(),
    };

    let allow_bare_error = allow_bare_error && cleaned.len() == 1 && actual_lines.len() == 1;
    for (&(line_no, exp), &act) in cleaned.iter().zip(&actual_lines) {
        let ok = exp == act || (allow_bare_error && corpus_error_matches(exp, act));
        if !ok {
            problems.push(format!(
                "{file}:{line_no}: `{input}`\n    expected: {exp:?}\n    actual:   {act:?}"
            ));
        }
    }
    let expected_len = cleaned.len();
    let actual_len = actual_lines.len();
    if expected_len > actual_len {
        let (line_no, exp) = cleaned[actual_len];
        problems.push(format!(
            "{file}:{line_no}: `{input}`: expected extra line {exp:?} (actual had {actual_len} line(s))"
        ));
    } else if actual_len > expected_len {
        let act = actual_lines[expected_len];
        problems.push(format!(
            "{file}:{prompt_line}: `{input}`: unexpected extra output line {act:?} (expected {expected_len} line(s))"
        ));
    }
}

/// Run one transcript block and return the number of prompts checked.
///
/// - `Book`: compares the whole block against trimmed expected text, with full error text.
/// - `Corpus`: compares line-by-line with `¶` space guards, bare `'name` errors, and `/ deviation:` exact rows.
///
/// `first_line` is the 0-based line index of `body[0]` in `file`.
pub fn check_transcript(
    file: &str,
    first_line: usize,
    body: &[&str],
    mut run: impl FnMut(&str) -> Result<Option<String>, String>,
    mode: TranscriptMode,
    problems: &mut Vec<String>,
) -> usize {
    let mut checked = 0;
    let mut idx = 0;
    let mut pending_deviation: Option<usize> = None;
    while idx < body.len() {
        let (n, line) = (first_line + idx + 1, body[idx]);
        idx += 1;
        if mode == TranscriptMode::Corpus && line.starts_with(DEVIATION_PREFIX) {
            let has_reason = line[DEVIATION_PREFIX.len()..]
                .strip_prefix(' ')
                .is_some_and(|reason| !reason.trim().is_empty());
            if !has_reason {
                problems.push(format!(
                    "{file}:{n}: deviation marker must be `/ deviation: <reason>`"
                ));
            }
            if let Some(prev) = pending_deviation {
                problems.push(format!(
                    "{file}:{n}: duplicate `/ deviation:` marker (previous at line {prev})"
                ));
            } else {
                pending_deviation = Some(n);
            }
            continue;
        }
        if !line.starts_with(PROMPT) {
            pending_deviation = None;
            if line.contains("oxidedb>") {
                problems.push(format!(
                    "{file}:{n}: `oxidedb>` not at the start of the line followed by a space: {line}"
                ));
            } else if mode == TranscriptMode::Corpus {
                problems.push(format!(
                    "{file}:{n}: unexpected line outside an expected block: {line:?}"
                ));
            } else if !line.trim().is_empty() {
                problems.push(format!(
                    "{file}:{n}: output with no prompt before it: {line}"
                ));
            }
            continue;
        }
        let allow_bare_error = pending_deviation.take().is_none();
        let input = line[PROMPT.len()..].trim();
        if input.is_empty() {
            problems.push(format!("{file}:{n}: empty prompt in a checked block"));
            continue;
        }
        let mut expected = Vec::new();
        while idx < body.len() {
            let next = body[idx];
            let ends_block = match mode {
                TranscriptMode::Book => next.contains("oxidedb>"),
                TranscriptMode::Corpus => {
                    next.starts_with("oxidedb>") || next.starts_with(DEVIATION_PREFIX)
                }
            };
            if ends_block {
                break;
            }
            expected.push((first_line + idx + 1, next));
            idx += 1;
        }
        if mode == TranscriptMode::Corpus && is_console_only_command(input) {
            problems.push(format!("{file}:{n}: console-only command in a corpus row"));
            continue;
        }
        let outcome = run(input);
        checked += 1;
        let actual = match &outcome {
            Ok(val) => val.as_deref(),
            Err(err) => Some(err.as_str()),
        };
        match mode {
            TranscriptMode::Book => {
                check_book_block(file, n, input, &expected, actual, problems);
            }
            TranscriptMode::Corpus => {
                check_corpus_block(
                    file,
                    n,
                    input,
                    &expected,
                    actual,
                    allow_bare_error && outcome.is_err(),
                    problems,
                );
            }
        }
    }
    if let Some(dev_line) = pending_deviation {
        problems.push(format!(
            "{file}:{dev_line}: `/ deviation:` has no prompt after it"
        ));
    }
    checked
}

pub fn reports(problems: &[String], needle: &str) -> bool {
    problems.iter().any(|p| p.contains(needle))
}
