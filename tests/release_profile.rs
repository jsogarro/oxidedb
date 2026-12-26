//! A session on the binary of whichever profile is under test. The library tests already run in
//! both profiles; this drives the binary's stdin loop, which they do not.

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

#[test]
fn a_chain_past_the_line_budget_is_rejected_without_aborting() {
    let out = session(&[format!("{}1", "1+".repeat(2000)), "1+1".into()]);
    assert!(out.contains("too long"), "{out:.200}");
    assert!(!out.contains("stack overflow"), "{out:.200}");
    assert!(
        out.lines().any(|l| l == "2"),
        "the session did not continue: {out:.200}"
    );
}
