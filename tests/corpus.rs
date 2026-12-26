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
    let checked = check_transcript(name, 0, &lines, run, TranscriptMode::Corpus, &mut problems);
    if checked == 0 && problems.is_empty() {
        problems.push(format!("{name}: contains no checked `oxidedb>` prompts"));
    }
    problems
}

fn check_book_with(name: &str, text: &str, run: impl FnMut(&str) -> Option<String>) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut problems = Vec::new();
    check_transcript(name, 0, &lines, run, TranscriptMode::Book, &mut problems);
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

fn read_corpus_file(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

#[test]
fn corpus_files_match() {
    let mut problems = Vec::new();
    for path in corpus_files() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        problems.extend(check_corpus(&name, &read_corpus_file(&path)));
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

#[test]
fn corpus_bare_error_rejects_colon_in_expected() {
    let p = check_corpus_with("colon.txt", "oxidedb> a\n'a:b\n", |_| {
        Some("'a:b: c".to_string())
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "colon.txt:2: "), "{p:?}");
    assert!(!reports(&p, "colon.txt:1: "), "{p:?}");
}

#[test]
fn corpus_bare_error_requires_space_after_colon() {
    let p = check_corpus_with("nospace.txt", "oxidedb> a\n'parse\n", |_| {
        Some("'parse:x".to_string())
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "nospace.txt:2: "), "{p:?}");
    assert!(!reports(&p, "nospace.txt:1: "), "{p:?}");
}

#[test]
fn corpus_bare_error_rejects_empty_detail() {
    let p = check_corpus_with("empty_detail.txt", "oxidedb> a\n'parse\n", |_| {
        Some("'parse: ".to_string())
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "empty_detail.txt:2: "), "{p:?}");
    assert!(!reports(&p, "empty_detail.txt:1: "), "{p:?}");
}

#[test]
fn corpus_bare_error_rejects_whitespace_in_expected() {
    let p = check_corpus_with("ws.txt", "oxidedb> a\n'type (Undefined variable)\n", |_| {
        Some("'type (Undefined variable): x".to_string())
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "ws.txt:2: "), "{p:?}");
    assert!(!reports(&p, "ws.txt:1: "), "{p:?}");
}

#[test]
fn corpus_bare_error_rejects_empty_name() {
    let p = check_corpus_with("empty_name.txt", "oxidedb> a\n'\n", |_| {
        Some("': x".to_string())
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "empty_name.txt:2: "), "{p:?}");
    assert!(!reports(&p, "empty_name.txt:1: "), "{p:?}");
}

#[test]
fn corpus_bare_error_rejects_multiline_expected() {
    let p = check_corpus_with("multi_exp.txt", "oxidedb> a\n'nyi\n2\n", |_| {
        Some("'nyi: x".to_string())
    });
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(reports(&p, "multi_exp.txt:2: "), "{p:?}");
    assert!(reports(&p, "multi_exp.txt:3: "), "{p:?}");
    assert!(!reports(&p, "multi_exp.txt:1: "), "{p:?}");
}

#[test]
fn corpus_bare_error_rejects_multiline_actual() {
    let p = check_corpus_with("multi_act.txt", "oxidedb> a\n'nyi\n", |_| {
        Some("'nyi: x\n2".to_string())
    });
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(reports(&p, "multi_act.txt:2: "), "{p:?}");
    assert!(reports(&p, "multi_act.txt:1: "), "{p:?}");
}

#[test]
fn corpus_deviation_applies_to_next_prompt_only() {
    let text = "\
/ deviation: x
oxidedb> a
'nyi: atom key
oxidedb> b
'parse
";
    let p = check_corpus_with("dev_once.txt", text, |line| match line {
        "a" => Some("'nyi: atom key".to_string()),
        "b" => Some("'parse: detail".to_string()),
        other => panic!("unexpected input {other:?}"),
    });
    assert_eq!(p, Vec::<String>::new());
}

#[test]
fn corpus_stray_line_before_prompt_reports_line() {
    let p = check_corpus_with("stray.txt", "hello\noxidedb> 1+1\n2\n", |_| {
        Some("2".to_string())
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "stray.txt:1: "), "{p:?}");
    assert!(!reports(&p, "stray.txt:3: "), "{p:?}");
}

#[test]
fn corpus_empty_prompt_reports_line() {
    let p = check_corpus_with("empty_prompt.txt", "oxidedb> \n", |_| None);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "empty_prompt.txt:1: "), "{p:?}");
}

#[test]
fn book_mode_treats_deviation_in_expected_as_plain_text() {
    let p = check_book_with("book_dev.txt", "oxidedb> 1+1\n2\n/ deviation: x\n", |_| {
        Some("2".to_string())
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "book_dev.txt:1: "), "{p:?}");
    assert!(!reports(&p, "book_dev.txt:3: "), "{p:?}");
}

#[test]
fn book_mode_treats_leading_deviation_as_stray_text() {
    let p = check_book_with(
        "book_lead_dev.txt",
        "/ deviation: x\noxidedb> 1+1\n2\n",
        |_| Some("2".to_string()),
    );
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "book_lead_dev.txt:1: "), "{p:?}");
    assert!(!reports(&p, "book_lead_dev.txt:2: "), "{p:?}");
}

#[test]
fn corpus_empty_file_fails() {
    let p = check_corpus_with("empty.txt", "", |_| panic!("should not run"));
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "empty.txt: "), "{p:?}");
}

#[test]
fn corpus_deviation_only_file_fails() {
    let p = check_corpus_with("dev_only.txt", "/ deviation: only metadata\n", |_| {
        panic!("should not run")
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "dev_only.txt: "), "{p:?}");
}

#[test]
fn corpus_unreadable_file_panic_names_path() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let err = std::panic::catch_unwind(|| read_corpus_file(dir)).unwrap_err();
    let msg = err
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| err.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert!(
        msg.contains(&dir.display().to_string()),
        "panic did not name path: {msg:?}"
    );
}

#[test]
fn corpus_bare_error_requires_leading_quote() {
    let p = check_corpus_with("no_quote.txt", "oxidedb> a\n2\n", |_| {
        Some("2: x".to_string())
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "no_quote.txt:2: "), "{p:?}");
    assert!(!reports(&p, "no_quote.txt:1: "), "{p:?}");
}

#[test]
fn book_mode_trims_trailing_blank_lines_of_expected() {
    let p = check_book_with("book_blank.txt", "oxidedb> 1+1\n2\n\n", |_| {
        Some("2".to_string())
    });
    assert_eq!(p, Vec::<String>::new());
}

#[test]
fn corpus_empty_string_actual_is_one_empty_line() {
    let p = check_corpus_with(
        "empty_actual.txt",
        "oxidedb> a\n\n",
        |_| Some(String::new()),
    );
    assert_eq!(p, Vec::<String>::new());
}

#[test]
fn corpus_midline_prompt_after_output_gets_dedicated_message() {
    let p = check_corpus_with("mid_prompt.txt", "oxidedb> a\n1\nx oxidedb> b\n", |_| {
        Some("1".to_string())
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "mid_prompt.txt:3: "), "{p:?}");
    assert!(reports(&p, "not at the start of the line"), "{p:?}");
    assert!(!reports(&p, "mid_prompt.txt:2: "), "{p:?}");
}

#[test]
fn corpus_input_reaches_runner_trimmed() {
    let mut calls = 0;
    let p = check_corpus_with("trimmed.txt", "oxidedb> 1+1 \n2\n", |line| {
        calls += 1;
        assert_eq!(line, "1+1");
        Some("2".to_string())
    });
    assert_eq!(calls, 1);
    assert_eq!(p, Vec::<String>::new());
}
