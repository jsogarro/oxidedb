//! Replays q conformance transcripts in `tests/corpus/*.txt` through the console print path.

mod common;

use common::{check_transcript, TranscriptMode};
use oxidedb::repl::Repl;
use std::fs;
use std::path::{Path, PathBuf};

fn check_corpus(name: &str, text: &str) -> Vec<String> {
    let mut repl = Repl::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut problems = Vec::new();
    let checked = check_transcript(
        name,
        0,
        &lines,
        |line| match repl.eval_line(line) {
            Ok(s) => s,
            Err(e) => Some(e.to_string()),
        },
        TranscriptMode::Corpus,
        &mut problems,
    );
    if checked == 0 {
        problems.push(format!("{name}: contains no `oxidedb>` prompts"));
    }
    problems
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
    assert!(reports(&p, "two.txt:3"), "{p:?}");
}

#[test]
fn corpus_trailing_space_difference_fails() {
    // `(1 2;3 40)` pads row 1 to width 2, giving `"1 2 "` on line 1.
    let missing_space = "oxidedb> (1 2;3 40)\n1 2\n3 40\n";
    let p = check_corpus("space.txt", missing_space);
    assert!(reports(&p, "space.txt:2"), "{p:?}");

    let unguarded = "oxidedb> (1 2;3 40)\n1 2 \n3 40\n";
    let p = check_corpus("unguarded.txt", unguarded);
    assert!(reports(&p, "unguarded.txt:2"), "{p:?}");

    let extra_space = "oxidedb> 1 2\n1 2 ¶\n";
    let p = check_corpus("extra.txt", extra_space);
    assert!(reports(&p, "extra.txt:2"), "{p:?}");

    let guarded_ok = "oxidedb> (1 2;3 40)\n1 2 ¶\n3 40\n";
    assert_eq!(check_corpus("ok.txt", guarded_ok), Vec::<String>::new());
}

#[test]
fn corpus_undefined_variable_named_type_fails_expected_type() {
    let p = check_corpus("undef.txt", "oxidedb> type\n'type\n");
    assert!(reports(&p, "undef.txt:2"), "{p:?}");

    let exact_undef = "oxidedb> type\n'type (Undefined variable)\n";
    assert_eq!(
        check_corpus("undef_ok.txt", exact_undef),
        Vec::<String>::new()
    );

    // A real error with a `: <detail>` suffix still matches bare `'name`.
    let with_detail = "oxidedb> 1f 2\n'parse\n";
    assert_eq!(
        check_corpus("detail_ok.txt", with_detail),
        Vec::<String>::new()
    );
}

#[test]
fn corpus_adjacent_deviation_rows_compare_exact_detail() {
    let wrong_detail = "\
/ deviation: roll not implemented
oxidedb> 3?10
'nyi: reshape
/ deviation: reshape not implemented
oxidedb> 2 2#1 2 3 4
'nyi: roll
";
    let p = check_corpus("dev_bad.txt", wrong_detail);
    assert!(reports(&p, "dev_bad.txt:3"), "{p:?}");
    assert!(reports(&p, "dev_bad.txt:6"), "{p:?}");

    let bare_nyi = "\
/ deviation: roll not implemented
oxidedb> 3?10
'nyi
";
    let p = check_corpus("dev_bare.txt", bare_nyi);
    assert!(reports(&p, "dev_bare.txt:3"), "{p:?}");

    let ok = "\
/ deviation: roll not implemented
oxidedb> 3?10
'nyi: roll
/ deviation: reshape not implemented
oxidedb> 2 2#1 2 3 4
'nyi: reshape
";
    assert_eq!(check_corpus("dev_ok.txt", ok), Vec::<String>::new());
}
