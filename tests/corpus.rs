//! Replays q conformance transcripts in `tests/corpus/*.txt` through `Repl::eval_line`
//! (console-only commands `exit`, `quit`, and `\\` are not replayed).
//!
//! Every line after a prompt, blank lines included, is expected output, so corpus files
//! carry no blank separator lines and no comment lines other than `/ deviation: <reason>`.
//! A deviation line goes directly before the prompt it describes; a literal trailing `¶`
//! is written doubled (`¶¶`); an output line cannot start with `oxidedb> `.

mod common;

use common::{check_transcript, reports, TranscriptMode};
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

fn corpus_files() -> Vec<(String, PathBuf)> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("tests").join("corpus");
    let mut files: Vec<PathBuf> = fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", root.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no .txt files in {}", root.display());
    files
        .into_iter()
        .map(|p| {
            let name = p
                .strip_prefix(manifest)
                .unwrap_or(&p)
                .to_string_lossy()
                .into_owned();
            (name, p)
        })
        .collect()
}

fn assert_one_problem_at(file: &str, text: &str, actual: Option<&str>, line: usize) {
    let p = check_corpus_with(file, text, |_| actual.map(str::to_string));
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, &format!("{file}:{line}: ")), "{p:?}");
}

fn check_corpus_file(name: &str, text: &str) -> Vec<String> {
    let mut repl = Repl::new();
    check_corpus_with(name, text, |line| {
        repl.eval_line(line).unwrap_or_else(|e| Some(e.to_string()))
    })
}

#[test]
fn corpus_files_match() {
    let mut problems = Vec::new();
    for (name, path) in corpus_files() {
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        problems.extend(check_corpus_file(&name, &text));
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

#[test]
fn corpus_each_file_gets_fresh_session() {
    assert_eq!(
        check_corpus_file("first.txt", "oxidedb> x:1\n"),
        Vec::<String>::new()
    );
    assert_eq!(
        check_corpus_file("second.txt", "oxidedb> x\n'x (Undefined variable)\n"),
        Vec::<String>::new()
    );
}

#[test]
fn corpus_problems_use_repo_path() {
    let (name, _) = corpus_files()
        .into_iter()
        .find(|(_, p)| p.file_name().is_some_and(|f| f == "smoke.txt"))
        .expect("tests/corpus/smoke.txt exists");
    let p = check_corpus_with(&name, "oxidedb> 1+1\n3\n", |_| Some("2".into()));
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "tests/corpus/smoke.txt:2: "), "{p:?}");
}

#[test]
fn corpus_multiline_mismatch_reports_differing_line() {
    assert_one_problem_at(
        "two.txt",
        "oxidedb> (1 2;3 4)\n1 2\n3 5\n",
        Some("1 2\n3 4"),
        3,
    );
}

#[test]
fn corpus_extra_expected_line_reports_extra_line() {
    assert_one_problem_at("extra_exp.txt", "oxidedb> 1+1\n2\n3\n", Some("2"), 3);
}

#[test]
fn corpus_missing_expected_output_reports_prompt_line() {
    assert_one_problem_at("missing.txt", "oxidedb> 1+1\n", Some("2"), 1);
}

#[test]
fn corpus_expected_line_for_silent_prompt_reports_line() {
    assert_one_problem_at("silent.txt", "oxidedb> x:1\n2\n", None, 2);
}

#[test]
fn corpus_missing_trailing_space_fails() {
    assert_one_problem_at(
        "space.txt",
        "oxidedb> (1 2;3 40)\n1 2\n3 40\n",
        Some("1 2 \n3 40"),
        2,
    );
}

#[test]
fn corpus_unguarded_trailing_space_fails() {
    assert_one_problem_at(
        "unguarded.txt",
        "oxidedb> (1 2;3 40)\n1 2 \n3 40\n",
        Some("1 2 \n3 40"),
        2,
    );
}

#[test]
fn corpus_extra_guarded_trailing_space_fails() {
    assert_one_problem_at("extra.txt", "oxidedb> 1 2\n1 2 ¶\n", Some("1 2"), 2);
}

#[test]
fn corpus_guarded_trailing_space_passes() {
    let p = check_corpus_with("ok.txt", "oxidedb> (1 2;3 40)\n1 2 ¶\n3 40\n", |_| {
        Some("1 2 \n3 40".into())
    });
    assert_eq!(p, Vec::<String>::new());
}

#[test]
fn corpus_guard_without_preceding_space_fails() {
    let p = check_corpus_with("bad_guard.txt", "oxidedb> 1+1\n2¶\n", |_| {
        Some("2".to_string())
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "bad_guard.txt:2: "), "{p:?}");
    assert!(reports(&p, "`¶` guard requires"), "{p:?}");
}

#[test]
fn corpus_guarded_two_trailing_spaces_passes() {
    let p = check_corpus_with("two_spaces.txt", "oxidedb> a\n1 2  ¶\n", |_| {
        Some("1 2  ".to_string())
    });
    assert_eq!(p, Vec::<String>::new());
}

#[test]
fn corpus_one_guarded_space_rejects_two_trailing_spaces() {
    assert_one_problem_at(
        "one_vs_two_spaces.txt",
        "oxidedb> a\n1 2 ¶\n",
        Some("1 2  "),
        2,
    );
}

#[test]
fn corpus_doubled_guard_matches_literal_pilcrow() {
    let p = check_corpus_with("pilcrow.txt", "oxidedb> a\na ¶¶\n", |_| {
        Some("a ¶".to_string())
    });
    assert_eq!(p, Vec::<String>::new());
}

#[test]
fn corpus_doubled_guard_matches_literal_pilcrow_in_deviation_row() {
    let p = check_corpus_with(
        "pilcrow_dev.txt",
        "/ deviation: literal pilcrow error\noxidedb> ¶\n'parse: unexpected character: ¶¶\n",
        |_| Some("'parse: unexpected character: ¶".to_string()),
    );
    assert_eq!(p, Vec::<String>::new());
}

#[test]
fn corpus_undefined_variable_named_type_fails_bare_error() {
    assert_one_problem_at(
        "undef.txt",
        "oxidedb> type\n'type\n",
        Some("'type (Undefined variable)"),
        2,
    );
}

#[test]
fn corpus_undefined_variable_named_type_matches_full_text() {
    let p = check_corpus_with(
        "undef_ok.txt",
        "oxidedb> type\n'type (Undefined variable)\n",
        |_| Some("'type (Undefined variable)".into()),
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
    assert_one_problem_at(
        "dev_bare.txt",
        "/ deviation: atom key\noxidedb> a\n'nyi\n",
        Some("'nyi: atom key"),
        3,
    );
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
fn corpus_bare_error_rejects_non_bare_patterns() {
    let cases = [
        ("'a:b", "'a:b: c"),
        ("'parse", "'parse:x"),
        ("'parse", "'parse: "),
        ("'parse", "'parse:  "),
        ("'parse", "'nyi: detail"),
        ("'type", "'typex: detail"),
        (
            "'type (Undefined variable)",
            "'type (Undefined variable): x",
        ),
        ("'", "': x"),
        ("2", "2: x"),
    ];
    for (expected, actual) in cases {
        let text = format!("oxidedb> a\n{expected}\n");
        let p = check_corpus_with("bare.txt", &text, |_| Some(actual.to_string()));
        assert_eq!(
            p.len(),
            1,
            "expected={expected:?}, actual={actual:?}: {p:?}"
        );
        assert!(
            reports(&p, "bare.txt:2: "),
            "expected={expected:?}, actual={actual:?}: {p:?}"
        );
    }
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
    assert_one_problem_at("stray.txt", "hello\noxidedb> 1+1\n2\n", Some("2"), 1);
}

#[test]
fn corpus_blank_line_before_first_prompt_fails() {
    assert_one_problem_at("lead_blank.txt", "\noxidedb> 1+1\n2\n", Some("2"), 1);
}

#[test]
fn corpus_blank_line_between_deviation_and_prompt_fails() {
    assert_one_problem_at(
        "dev_gap.txt",
        "/ deviation: reason\n\noxidedb> a\n'nyi: atom key\n",
        Some("'nyi: atom key"),
        2,
    );
}

#[test]
fn corpus_empty_prompt_reports_line() {
    assert_one_problem_at("empty_prompt.txt", "oxidedb> \n", None, 1);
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
    assert!(reports(&p, "dev_only.txt:1: "), "{p:?}");
}

#[test]
fn corpus_orphan_deviation_after_bare_error_fails() {
    assert_one_problem_at(
        "orphan_err.txt",
        "oxidedb> a\n'nyi\n/ deviation: atom key\n",
        Some("'nyi: keyed table"),
        3,
    );
}

#[test]
fn corpus_orphan_deviation_after_normal_row_fails() {
    assert_one_problem_at(
        "orphan_ok.txt",
        "oxidedb> 1+1\n2\n/ deviation: forgot the row\n",
        Some("2"),
        3,
    );
}

#[test]
fn corpus_deviation_missing_reason_fails() {
    assert_one_problem_at(
        "dev_empty.txt",
        "/ deviation:\noxidedb> a\n'nyi: atom key\n",
        Some("'nyi: atom key"),
        1,
    );
}

#[test]
fn corpus_deviation_blank_reason_fails() {
    assert_one_problem_at(
        "dev_blank.txt",
        "/ deviation:   \noxidedb> a\n'nyi: atom key\n",
        Some("'nyi: atom key"),
        1,
    );
}

#[test]
fn corpus_deviation_missing_space_before_reason_fails() {
    assert_one_problem_at(
        "dev_typo.txt",
        "/ deviation:typo\noxidedb> a\n'nyi: atom key\n",
        Some("'nyi: atom key"),
        1,
    );
}

#[test]
fn corpus_malformed_deviation_still_marks_next_prompt() {
    let p = check_corpus_with(
        "dev_malformed_marks.txt",
        "/ deviation:\noxidedb> a\n'nyi\n",
        |_| Some("'nyi: atom key".to_string()),
    );
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(reports(&p, "dev_malformed_marks.txt:1: "), "{p:?}");
    assert!(reports(&p, "dev_malformed_marks.txt:3: "), "{p:?}");
    assert!(!reports(&p, "dev_malformed_marks.txt:2: "), "{p:?}");
}

#[test]
fn corpus_two_deviation_markers_before_prompt_fails_at_second() {
    assert_one_problem_at(
        "dev_two.txt",
        "/ deviation: first\n/ deviation: second\noxidedb> a\n'nyi: atom key\n",
        Some("'nyi: atom key"),
        2,
    );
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
fn corpus_empty_string_actual_needs_blank_expected_line() {
    assert_one_problem_at("blank_missing.txt", "oxidedb> a\n", Some(""), 1);
}

#[test]
fn corpus_blank_expected_line_rejects_no_output() {
    assert_one_problem_at("blank_for_none.txt", "oxidedb> a\n\n", None, 2);
}

#[test]
fn corpus_two_blank_lines_actual_rejects_one_blank_expected_line() {
    assert_one_problem_at("blank_extra.txt", "oxidedb> a\n\n", Some("\n"), 1);
}

#[test]
fn corpus_midline_prompt_in_output_matches() {
    let p = check_corpus_with("mid_out.txt", "oxidedb> s\n\"a oxidedb> b\"\n", |_| {
        Some("\"a oxidedb> b\"".to_string())
    });
    assert_eq!(p, Vec::<String>::new());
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
