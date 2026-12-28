//! Replays q conformance transcripts in `tests/corpus/*.txt` through `Repl::eval_line`
//! (console-only commands `exit`, `quit`, and `\\` are rejected).
//!
//! Every line after a prompt, blank lines included, is expected output, so corpus files
//! carry no blank separator lines and no comment lines other than `/ deviation: <reason>`.
//! A deviation line goes directly before the prompt it describes. A trailing `¶` on an
//! expected line is always a guard, so a line that really ends in `¶` takes one more (`¶¶`).
//! An output line cannot start with `oxidedb>` or `/ deviation:`.

mod common;

use common::{check_transcript, reports, TranscriptMode};
use oxidedb::repl::{on_interpreter_thread, Repl};
use std::fs;
use std::path::{Path, PathBuf};

fn check_corpus_with(
    name: &str,
    text: &str,
    run: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut problems = Vec::new();
    let checked = check_transcript(name, 0, &lines, run, TranscriptMode::Corpus, &mut problems);
    if checked == 0 && problems.is_empty() {
        problems.push(format!("{name}: contains no checked `oxidedb>` prompts"));
    }
    problems
}

fn corpus_files() -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("tests").join("corpus");
    let mut files: Vec<PathBuf> = fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", root.display()))
        .map(|e| {
            let path = e.unwrap().path();
            assert!(
                path.is_file() && path.extension().is_some_and(|x| x == "txt"),
                "unexpected entry in corpus directory (expected .txt file): {}",
                path.display()
            );
            path
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no .txt files in {}", root.display());
    files
        .into_iter()
        .map(|p| {
            p.strip_prefix(manifest)
                .expect("corpus path under CARGO_MANIFEST_DIR")
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn to_owned_outcome(actual: Result<Option<&str>, &str>) -> Result<Option<String>, String> {
    match actual {
        Ok(v) => Ok(v.map(str::to_string)),
        Err(e) => Err(e.to_string()),
    }
}

fn assert_clean(file: &str, text: &str, actual: Result<Option<&str>, &str>) {
    let p = check_corpus_with(file, text, |_| to_owned_outcome(actual));
    assert_eq!(p, Vec::<String>::new());
}

fn assert_one_problem_at(file: &str, text: &str, actual: Result<Option<&str>, &str>, line: usize) {
    let p = check_corpus_with(file, text, |_| to_owned_outcome(actual));
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, &format!("{file}:{line}: ")), "{p:?}");
}

fn check_corpus_file(name: &str, text: &str) -> Vec<String> {
    let mut repl = Repl::new();
    check_corpus_with(name, text, |line| {
        repl.eval_line(line).map_err(|e| e.to_string())
    })
}

#[test]
fn corpus_files_match() {
    on_interpreter_thread(|| {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut problems = Vec::new();
        for name in corpus_files() {
            let path = manifest.join(&name);
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
            problems.extend(check_corpus_file(&name, &text));
        }
        assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
    })
    .unwrap();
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
    let files = corpus_files();
    assert!(
        files.iter().all(|name| name.starts_with("tests/corpus/")),
        "{files:?}"
    );
}

#[test]
fn corpus_multiline_mismatch_reports_differing_line() {
    assert_one_problem_at(
        "two.txt",
        "oxidedb> (1 2;3 4)\n1 2\n3 5\n",
        Ok(Some("1 2\n3 4")),
        3,
    );
}

#[test]
fn corpus_extra_expected_line_reports_extra_line() {
    assert_one_problem_at("extra_exp.txt", "oxidedb> 1+1\n2\n3\n", Ok(Some("2")), 3);
}

#[test]
fn corpus_missing_expected_output_reports_prompt_line() {
    assert_one_problem_at("missing.txt", "oxidedb> 1+1\n", Ok(Some("2")), 1);
}

#[test]
fn corpus_missing_trailing_space_fails() {
    assert_one_problem_at(
        "space.txt",
        "oxidedb> (1 2;3 40)\n1 2\n3 40\n",
        Ok(Some("1 2 \n3 40")),
        2,
    );
}

#[test]
fn corpus_unguarded_trailing_space_fails() {
    assert_one_problem_at(
        "unguarded.txt",
        "oxidedb> (1 2;3 40)\n1 2 \n3 40\n",
        Ok(Some("1 2 \n3 40")),
        2,
    );
}

#[test]
fn corpus_guard_without_preceding_space_fails() {
    let p = check_corpus_with("bad_guard.txt", "oxidedb> 1+1\n2¶\n", |_| {
        Ok(Some("2".to_string()))
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "bad_guard.txt:2: "), "{p:?}");
    assert!(reports(&p, "`¶` guard requires"), "{p:?}");
}

#[test]
fn corpus_guarded_two_trailing_spaces_passes() {
    assert_clean("two_spaces.txt", "oxidedb> a\n1 2  ¶\n", Ok(Some("1 2  ")));
}

#[test]
fn corpus_one_guarded_space_rejects_two_trailing_spaces() {
    assert_one_problem_at(
        "one_vs_two_spaces.txt",
        "oxidedb> a\n1 2 ¶\n",
        Ok(Some("1 2  ")),
        2,
    );
}

#[test]
fn corpus_doubled_guard_matches_literal_pilcrow() {
    assert_clean("pilcrow.txt", "oxidedb> a\na ¶¶\n", Ok(Some("a ¶")));
}

#[test]
fn corpus_doubled_guard_matches_literal_pilcrow_in_deviation_row() {
    assert_clean(
        "pilcrow_dev.txt",
        "/ deviation: literal pilcrow error\noxidedb> ¶\n'parse: unexpected character: ¶¶\n",
        Err("'parse: unexpected character: ¶"),
    );
}

#[test]
fn corpus_undefined_variable_named_type_fails_bare_error() {
    assert_one_problem_at(
        "undef.txt",
        "oxidedb> type\n'type\n",
        Err("'type (Undefined variable)"),
        2,
    );
}

#[test]
fn corpus_bare_error_matches_detail() {
    assert_clean(
        "detail_ok.txt",
        "oxidedb> bad\n'parse\n",
        Err("'parse: unexpected token"),
    );
}

#[test]
fn corpus_bare_error_rejects_ok_value() {
    assert_one_problem_at(
        "bare_ok.txt",
        "oxidedb> a\n'type\n",
        Ok(Some("'type: x")),
        2,
    );
}

#[test]
fn corpus_bare_error_matches_err_value() {
    assert_clean("bare_err.txt", "oxidedb> a\n'type\n", Err("'type: x"));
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
        "a" => Err("'nyi: atom key".to_string()),
        "b" => Err("'nyi: keyed table".to_string()),
        other => panic!("unexpected input {other:?}"),
    });
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(reports(&p, "dev_bad.txt:3: "), "{p:?}");
    assert!(reports(&p, "dev_bad.txt:6: "), "{p:?}");
}

#[test]
fn corpus_deviation_bare_error_fails() {
    assert_one_problem_at(
        "dev_bare.txt",
        "/ deviation: atom key\noxidedb> a\n'nyi\n",
        Err("'nyi: atom key"),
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
        "a" => Err("'nyi: atom key".to_string()),
        "b" => Err("'nyi: keyed table".to_string()),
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
        assert_one_problem_at("bare.txt", &text, Err(actual), 2);
    }
}

#[test]
fn corpus_bare_error_rejects_multiline_expected() {
    let p = check_corpus_with("multi_exp.txt", "oxidedb> a\n'nyi\n2\n", |_| {
        Err("'nyi: x".to_string())
    });
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(reports(&p, "multi_exp.txt:2: "), "{p:?}");
    assert!(reports(&p, "multi_exp.txt:3: "), "{p:?}");
}

#[test]
fn corpus_bare_error_rejects_multiline_actual() {
    let p = check_corpus_with("multi_act.txt", "oxidedb> a\n'nyi\n", |_| {
        Err("'nyi: x\n2".to_string())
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
        "a" => Err("'nyi: atom key".to_string()),
        "b" => Err("'parse: detail".to_string()),
        other => panic!("unexpected input {other:?}"),
    });
    assert_eq!(p, Vec::<String>::new());
}

#[test]
fn corpus_blank_line_before_first_prompt_fails() {
    assert_one_problem_at("lead_blank.txt", "\noxidedb> 1+1\n2\n", Ok(Some("2")), 1);
}

#[test]
fn corpus_blank_line_between_deviation_and_prompt_fails() {
    assert_one_problem_at(
        "dev_gap.txt",
        "/ deviation: reason\n\noxidedb> a\n'nyi\n",
        Err("'nyi: atom key"),
        2,
    );
}

#[test]
fn corpus_stray_line_clears_pending_deviation() {
    assert_one_problem_at(
        "dev_stray.txt",
        "/ deviation: reason\nstray line\noxidedb> b\n'parse\n",
        Err("'parse: unexpected token"),
        2,
    );
}

#[test]
fn corpus_empty_prompt_reports_line() {
    let p = check_corpus_with("empty_prompt.txt", "oxidedb> \n", |_| {
        panic!("should not run")
    });
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "empty_prompt.txt:1: "), "{p:?}");
    assert!(reports(&p, "empty prompt"), "{p:?}");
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
    assert!(reports(&p, "has no prompt after it"), "{p:?}");
}

#[test]
fn corpus_orphan_deviation_after_bare_error_fails() {
    assert_one_problem_at(
        "orphan_err.txt",
        "oxidedb> a\n'nyi\n/ deviation: atom key\n",
        Err("'nyi: keyed table"),
        3,
    );
}

#[test]
fn corpus_deviation_blank_reason_fails() {
    assert_one_problem_at(
        "dev_blank.txt",
        "/ deviation:   \noxidedb> a\n'nyi: atom key\n",
        Err("'nyi: atom key"),
        1,
    );
}

#[test]
fn corpus_deviation_missing_space_before_reason_fails() {
    let p = check_corpus_with(
        "dev_typo.txt",
        "/ deviation:typo\noxidedb> a\n'nyi: atom key\n",
        |_| Err("'nyi: atom key".to_string()),
    );
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "dev_typo.txt:1: "), "{p:?}");
    assert!(reports(&p, "deviation marker must be"), "{p:?}");
}

#[test]
fn corpus_malformed_deviation_still_marks_next_prompt() {
    let p = check_corpus_with(
        "dev_malformed_marks.txt",
        "/ deviation:\noxidedb> a\n'nyi\n",
        |_| Err("'nyi: atom key".to_string()),
    );
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(reports(&p, "dev_malformed_marks.txt:1: "), "{p:?}");
    assert!(reports(&p, "dev_malformed_marks.txt:3: "), "{p:?}");
}

#[test]
fn corpus_two_deviation_markers_before_prompt_fails_at_second() {
    let p = check_corpus_with(
        "dev_two.txt",
        "/ deviation: first\n/ deviation: second\noxidedb> a\n'nyi\n",
        |_| Err("'nyi: atom key".to_string()),
    );
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(reports(&p, "dev_two.txt:2: "), "{p:?}");
    assert!(reports(&p, "duplicate `/ deviation:`"), "{p:?}");
    assert!(reports(&p, "dev_two.txt:4: "), "{p:?}");
}

#[test]
fn corpus_empty_string_actual_needs_blank_expected_line() {
    assert_one_problem_at("blank_missing.txt", "oxidedb> a\n", Ok(Some("")), 1);
}

#[test]
fn corpus_blank_expected_line_rejects_no_output() {
    assert_one_problem_at("blank_for_none.txt", "oxidedb> a\n\n", Ok(None), 2);
}

#[test]
fn corpus_two_blank_lines_actual_rejects_one_blank_expected_line() {
    assert_one_problem_at("blank_extra.txt", "oxidedb> a\n\n", Ok(Some("\n")), 1);
}

#[test]
fn corpus_midline_prompt_in_output_matches() {
    assert_clean(
        "mid_out.txt",
        "oxidedb> s\n\"a oxidedb> b\"\n",
        Ok(Some("\"a oxidedb> b\"")),
    );
}

#[test]
fn corpus_input_reaches_runner_trimmed() {
    let mut calls = 0;
    let p = check_corpus_with("trimmed.txt", "oxidedb> 1+1 \n2\n", |line| {
        calls += 1;
        assert_eq!(line, "1+1");
        Ok(Some("2".to_string()))
    });
    assert_eq!(calls, 1);
    assert_eq!(p, Vec::<String>::new());
}

fn assert_console_only_rejected(file: &str, text: &str) {
    let p = check_corpus_with(file, text, |_| panic!("should not run"));
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, &format!("{file}:1: ")), "{p:?}");
    assert!(reports(&p, "console-only command in a corpus row"), "{p:?}");
}

#[test]
fn corpus_console_only_exit_fails() {
    assert_console_only_rejected("exit.txt", "oxidedb> exit\n");
}

#[test]
fn corpus_console_only_quit_fails() {
    assert_console_only_rejected("quit.txt", "oxidedb> quit\n");
}

#[test]
fn corpus_console_only_double_backslash_fails() {
    assert_console_only_rejected("bs.txt", "oxidedb> \\\\\n");
}

#[test]
fn corpus_console_only_double_backslash_with_whitespace_fails() {
    assert_console_only_rejected("bs_ws.txt", "oxidedb> \\\\ note\n");
}

#[test]
fn corpus_prompt_typo_at_line_one_fails() {
    let p = check_corpus_with("typo1.txt", "oxidedb>2+2\n", |_| panic!("should not run"));
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "typo1.txt:1: "), "{p:?}");
    assert!(
        reports(&p, "not at the start of the line followed by a space"),
        "{p:?}"
    );
}

#[test]
fn corpus_prompt_typo_after_first_row_fails_at_typo_line() {
    let mut calls = 0;
    let p = check_corpus_with("typo_after.txt", "oxidedb> 1+1\n2\noxidedb>2+2\n", |line| {
        calls += 1;
        assert_eq!(line, "1+1");
        Ok(Some("2".to_string()))
    });
    assert_eq!(calls, 1);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(reports(&p, "typo_after.txt:3: "), "{p:?}");
    assert!(
        reports(&p, "not at the start of the line followed by a space"),
        "{p:?}"
    );
}
