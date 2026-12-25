use oxidedb::language::interpreter::Interpreter;
use oxidedb::repl::{ReadlineOutcome, Repl};
use rustyline::error::ReadlineError;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn run(name: &str, bytes: &[u8]) -> Output {
    let path: PathBuf = std::env::temp_dir().join(format!(
        "oxidedb_run_file_{}_{}.o",
        std::process::id(),
        name
    ));
    std::fs::write(&path, bytes).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_oxidedb"))
        .arg(&path)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&path);
    out
}

#[test]
fn run_file_accepts_utf8_bom() {
    let out = run("bom", b"\xEF\xBB\xBF1+2\n");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "3");
}

#[test]
fn run_file_reports_error_once_and_fails() {
    let out = run("err", b"1+2\n1 +\n9\n");
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(stderr.matches("'parse").count(), 1, "stderr: {stderr}");
    assert!(
        stderr.contains("line 2: 'parse: unexpected end of input"),
        "stderr: {stderr}"
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "3");
}

#[test]
fn run_file_crlf_ok() {
    let out = run("crlf", b"1+2\r\n4*5\r\n");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "3\n20");
}

#[test]
fn repl_eval_line_ok_and_err() {
    let mut repl = Repl::new();
    assert_eq!(repl.eval_line("1+2").unwrap(), Some("3".to_string()));
    assert!(repl.eval_line("1 +").is_err());
    assert_eq!(repl.eval_line("2*3").unwrap(), Some("6".to_string()));
    assert_eq!(repl.eval_line("// note").unwrap(), None);
}

#[test]
fn interpreter_eval_line_some_none_err() {
    let mut i = Interpreter::new();
    assert!(i.eval_line("1+2").unwrap().is_some());
    assert!(i.eval_line("// only a comment").unwrap().is_none());
    assert!(i.eval_line("   ").unwrap().is_none());
    assert!(i.eval_line("1 +").is_err());
    assert!(i.eval_line("undefined_var").is_err()); // evaluation-stage error
}

#[test]
fn repl_errors_go_to_stderr_results_to_stdout() {
    let home = std::env::temp_dir().join(format!("oxidedb_home_{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_oxidedb"))
        .env("HOME", &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"1 +\n/ note\n2+3\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let (o, e) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(e.contains("'parse"), "stderr: {e}");
    assert!(!o.contains("'parse"), "stdout: {o}");
    assert!(o.contains('5'), "stdout: {o}");
    // Two banner lines, then only the result: the comment-only line prints nothing.
    let shown = o.replace("oxidedb> ", "");
    let lines: Vec<&str> = shown
        .lines()
        .filter(|l| !l.is_empty() && *l != "Goodbye!")
        .collect();
    assert_eq!(lines.len(), 3, "stdout: {o}");
    assert_eq!(lines[2], "5", "stdout: {o}");
    assert!(!home.join(".oxidedb_history").exists());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn repl_piped_stdin_under_dumb_term_omits_prompt() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_oxidedb"))
        .env("TERM", "dumb")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"\n1+1\n   \n2*3\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("oxidedb>"), "stdout: {stdout}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(lines.contains(&"2"), "stdout: {stdout}");
    assert!(lines.contains(&"6"), "stdout: {stdout}");
    assert_eq!(lines.last(), Some(&"Goodbye!"), "stdout: {stdout}");
}

#[test]
fn repl_piped_stdin_reports_invalid_utf8_and_continues() {
    for input in [
        &b"1+1\n\"\xe9\"\n2+2\n"[..],
        &b"1+1\n\xff\xfe\n2+2\n"[..],
        &b"\xEF\xBB\xBF1+1\n\"\xe9\"\n2+2\n"[..],
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_oxidedb"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "expected zero exit, got {:?}, stderr: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(
            stderr.trim(),
            "'parse: invalid UTF-8",
            "expected per-line UTF-8 error on stderr, got: {stderr}"
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        let lines: Vec<&str> = stdout.lines().collect();
        assert!(lines.contains(&"2"), "stdout: {stdout}");
        assert!(lines.contains(&"4"), "stdout: {stdout}");
        assert_eq!(lines.last(), Some(&"Goodbye!"), "stdout: {stdout}");
    }
}

#[test]
fn repl_piped_stdin_accepts_utf8_bom() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_oxidedb"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"\xEF\xBB\xBF1+1\n3\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.is_empty(), "stderr: {stderr}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(lines.contains(&"2"), "stdout: {stdout}");
    assert!(lines.contains(&"3"), "stdout: {stdout}");
    assert_eq!(lines.last(), Some(&"Goodbye!"), "stdout: {stdout}");
}

#[test]
fn piped_stdin_real_read_error_stays_fatal() {
    struct FailingReader(std::io::ErrorKind);
    impl std::io::Read for FailingReader {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(self.0, "read failed"))
        }
    }

    for kind in [std::io::ErrorKind::Other, std::io::ErrorKind::InvalidData] {
        let mut repl = Repl::new();
        let err = repl
            .run_piped_from(std::io::BufReader::new(FailingReader(kind)))
            .expect_err("real read error should fail");
        assert!(
            err.to_string().contains("cannot read stdin"),
            "unexpected error: {err:#}"
        );
    }
}

#[test]
fn interactive_readline_error_outcome_distinguishes_eof_from_real_errors() {
    assert_eq!(
        Repl::readline_outcome(&ReadlineError::Interrupted),
        ReadlineOutcome::Continue
    );
    assert_eq!(
        Repl::readline_outcome(&ReadlineError::Eof),
        ReadlineOutcome::Exit
    );
    assert_eq!(
        Repl::readline_outcome(&ReadlineError::Io(std::io::Error::other("read failed"))),
        ReadlineOutcome::Fail
    );
}
