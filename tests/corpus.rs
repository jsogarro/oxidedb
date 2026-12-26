//! Replays q conformance transcripts in `tests/corpus/*.txt` through the console print path.
//!
//! Every line after a prompt, blank lines included, is expected output, so corpus files
//! carry no blank separator lines and no comment lines other than `/ deviation:`.

mod common;

use common::{check_transcript, TranscriptMode};
use oxidedb::repl::Repl;
use std::fs;
use std::path::{Path, PathBuf};

fn check_corpus_with(
    name: &str,
    text: &str,
    run: impl FnMut(&str) -> Option<String>,
) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut problems = Vec::new();
    check_transcript(name, 0, &lines, run, TranscriptMode::Corpus, &mut problems);
    problems
}

fn check_corpus(name: &str, text: &str) -> Vec<String> {
    let mut repl = Repl::new();
    check_corpus_with(name, text, |line| {
        repl.eval_line(line).unwrap_or_else(|e| Some(e.to_string()))
    })
}

fn corpus_files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("corpus");
    let mut files: Vec<PathBuf> = fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", root.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no .txt files in {}", root.display());
    files
}

fn reports(problems: &[String], needle: &str) -> bool {
    problems.iter().any(|p| p.contains(needle))
}

#[test]
fn corpus_files_match() {
    let mut problems = Vec::new();
    for path in corpus_files() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        problems.extend(check_corpus(&name, &fs::read_to_string(&path).unwrap()));
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

#[test]
fn corpus_multiline_mismatch_reports_differing_line() {
    let text = "oxidedb> (1 2;3 4)\n1 2\n3 5\n";
    let p = check_corpus("two.txt", text);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "two.txt:3: "), "{p:?}");
    assert!(!reports(&p, "two.txt:2: "), "{p:?}");
}

#[test]
fn corpus_extra_expected_line_reports_extra_line() {
    let p = check_corpus("extra_exp.txt", "oxidedb> 1+1\n2\n3\n");
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "extra_exp.txt:3: "), "{p:?}");
    assert!(!reports(&p, "extra_exp.txt:2: "), "{p:?}");
}

#[test]
fn corpus_missing_expected_output_reports_prompt_line() {
    let p = check_corpus("missing.txt", "oxidedb> 1+1\n");
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "missing.txt:1: "), "{p:?}");
    assert!(!reports(&p, "missing.txt:2: "), "{p:?}");
}

#[test]
fn corpus_expected_line_for_silent_prompt_reports_line() {
    let p = check_corpus("silent.txt", "oxidedb> x:1\n2\n");
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "silent.txt:2: "), "{p:?}");
    assert!(!reports(&p, "silent.txt:1: "), "{p:?}");
}

#[test]
fn corpus_missing_trailing_space_fails() {
    // `(1 2;3 40)` pads row 1 to width 2, giving `"1 2 "` on line 1.
    let p = check_corpus("space.txt", "oxidedb> (1 2;3 40)\n1 2\n3 40\n");
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "space.txt:2: "), "{p:?}");
    assert!(!reports(&p, "space.txt:3: "), "{p:?}");
}

#[test]
fn corpus_unguarded_trailing_space_fails() {
    let p = check_corpus("unguarded.txt", "oxidedb> (1 2;3 40)\n1 2 \n3 40\n");
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "unguarded.txt:2: "), "{p:?}");
    assert!(!reports(&p, "unguarded.txt:3: "), "{p:?}");
}

#[test]
fn corpus_extra_guarded_trailing_space_fails() {
    let p = check_corpus("extra.txt", "oxidedb> 1 2\n1 2 ¶\n");
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "extra.txt:2: "), "{p:?}");
    assert!(!reports(&p, "extra.txt:1: "), "{p:?}");
}

#[test]
fn corpus_guarded_trailing_space_passes() {
    let text = "oxidedb> (1 2;3 40)\n1 2 ¶\n3 40\n";
    assert_eq!(check_corpus("ok.txt", text), Vec::<String>::new());
}

#[test]
fn corpus_guard_without_preceding_space_fails() {
    let p = check_corpus("bad_guard.txt", "oxidedb> 1+1\n2¶\n");
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "bad_guard.txt:2: "), "{p:?}");
    assert!(!reports(&p, "bad_guard.txt:1: "), "{p:?}");
}

#[test]
fn corpus_undefined_variable_named_type_fails_bare_error() {
    let p = check_corpus("undef.txt", "oxidedb> type\n'type\n");
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "undef.txt:2: "), "{p:?}");
    assert!(!reports(&p, "undef.txt:1: "), "{p:?}");
}

#[test]
fn corpus_undefined_variable_named_type_matches_full_text() {
    let p = check_corpus(
        "undef_ok.txt",
        "oxidedb> type\n'type (Undefined variable)\n",
    );
    assert_eq!(p, Vec::<String>::new());
}

#[test]
fn corpus_bare_error_matches_detail() {
    let p = check_corpus_with("detail_ok.txt", "oxidedb> bad\n'parse\n", |_| {
        Some("'parse: unexpected token".to_string())
    });
    assert_eq!(p, Vec::<String>::new());
}

#[test]
fn corpus_deviation_wrong_detail_fails() {
    let text = "\
/ deviation: atom key
oxidedb> a
'nyi: keyed table
/ deviation: keyed table
oxidedb> b
'nyi: atom key
";
    let p = check_corpus_with("dev_bad.txt", text, |line| match line {
        "a" => Some("'nyi: atom key".to_string()),
        "b" => Some("'nyi: keyed table".to_string()),
        other => panic!("unexpected input {other:?}"),
    });
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(reports(&p, "dev_bad.txt:3: "), "{p:?}");
    assert!(reports(&p, "dev_bad.txt:6: "), "{p:?}");
    assert!(!reports(&p, "dev_bad.txt:2: "), "{p:?}");
    assert!(!reports(&p, "dev_bad.txt:5: "), "{p:?}");
}

#[test]
fn corpus_deviation_bare_error_fails() {
    let text = "\
/ deviation: atom key
oxidedb> a
'nyi
";
    let p = check_corpus_with("dev_bare.txt", text, |_| Some("'nyi: atom key".to_string()));
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "dev_bare.txt:3: "), "{p:?}");
    assert!(!reports(&p, "dev_bare.txt:2: "), "{p:?}");
}

#[test]
fn corpus_deviation_exact_rows_pass() {
    let text = "\
/ deviation: atom key
oxidedb> a
'nyi: atom key
/ deviation: keyed table
oxidedb> b
'nyi: keyed table
";
    let p = check_corpus_with("dev_ok.txt", text, |line| match line {
        "a" => Some("'nyi: atom key".to_string()),
        "b" => Some("'nyi: keyed table".to_string()),
        other => panic!("unexpected input {other:?}"),
    });
    assert_eq!(p, Vec::<String>::new());
}
