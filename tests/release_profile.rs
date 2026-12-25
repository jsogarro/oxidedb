//! Results that must be identical in the debug and release profiles. CI runs the suite in both,
//! so these run against the binary of whichever profile is under test, not the library.

use std::io::Write;
use std::process::{Command, Stdio};

/// Feeds `lines` to the binary's stdin session and returns its combined stdout and stderr.
fn session(lines: &[String]) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_oxidedb"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for line in lines {
        writeln!(stdin, "{line}").unwrap();
    }
    writeln!(stdin, "exit").unwrap();
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{:?}", out.status);
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn chain(operators: usize) -> String {
    format!("{}1", "1+".repeat(operators))
}

#[test]
fn integer_overflow_is_an_error_not_a_wrap() {
    // A deliberate deviation from q, which wraps to 0N; release builds drop overflow checks, so
    // the interpreter must not rely on them.
    let out = session(&[
        "9223372036854775807+1".into(),
        "9223372036854775806+1".into(),
    ]);
    assert!(out.contains("'overflow"), "{out}");
    // the neighbouring sum still evaluates: its result is the long maximum, shown as 0W
    assert!(out.lines().any(|l| l == "0W"), "{out}");
}

#[test]
fn a_chain_at_the_line_budget_evaluates() {
    let out = session(&[chain(1999)]);
    assert!(out.lines().any(|l| l == "2000"), "{out:.200}");
}

#[test]
fn a_chain_past_the_line_budget_is_rejected_without_aborting() {
    let out = session(&[chain(2000), "1+1".into()]);
    assert!(out.contains("too long"), "{out:.200}");
    assert!(!out.contains("stack overflow"), "{out:.200}");
    assert!(
        out.lines().any(|l| l == "2"),
        "the session did not continue: {out:.200}"
    );
}
