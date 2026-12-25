//! A stderr whose reader has gone away (`oxidedb script.o 2>&1 >/dev/null | true`) does not
//! panic: the run goes on and its status is the script's. Its own test binary, like
//! `broken_pipe.rs`, so no other child of the process holds the pipe open.

use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_oxidedb");

/// Runs `script` as a file with a stderr pipe that nobody reads.
fn run_with_closed_stderr(name: &str, script: &str) -> Output {
    let path = std::env::temp_dir().join(format!("oxidedb_{name}_{}.o", std::process::id()));
    std::fs::write(&path, script).unwrap();
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let out = Command::new(BIN)
        .arg(&path)
        .stdout(Stdio::piped())
        .stderr(writer)
        .output()
        .unwrap();
    std::fs::remove_file(&path).unwrap();
    out
}

#[test]
fn a_closed_stderr_does_not_panic_the_run() {
    let ok = run_with_closed_stderr("stderr_ok", "til 3\n");
    assert_eq!(ok.status.code(), Some(0), "{ok:?}");
    assert_eq!(String::from_utf8_lossy(&ok.stdout), "0 1 2\n");

    let failing = run_with_closed_stderr("stderr_err", "1+`a\n");
    assert_eq!(failing.status.code(), Some(1), "{failing:?}");
}
