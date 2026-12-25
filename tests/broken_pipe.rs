//! A reader that goes away (`oxidedb script.o | head -c 5`) ends the run quietly: no panic
//! message, and an exit status other than the 101 of a panic.

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_oxidedb");

/// Reads 5 bytes of the child's stdout, closes the pipe, and returns what the child said on
/// stderr and its exit status. `til 100000` prints far more than a pipe holds, so the child
/// must meet the closed pipe.
fn close_after_five_bytes(mut child: Child) -> (String, std::process::ExitStatus) {
    let mut stdout = child.stdout.take().unwrap();
    stdout.read_exact(&mut [0; 5]).unwrap();
    drop(stdout);
    let out = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status,
    )
}

fn assert_quiet_exit(stderr: &str, status: std::process::ExitStatus) {
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert_ne!(status.code(), Some(101), "{stderr}");
    assert!(status.success(), "{status:?}: {stderr}");
}

// One test, so no other child of this process is being spawned while a pipe is open: a child
// forked meanwhile can hold the read end open until it execs, and the write would not fail.
#[test]
fn a_closed_stdout_ends_the_run_without_a_panic() {
    let script = std::env::temp_dir().join(format!("oxidedb_broken_pipe_{}.o", std::process::id()));
    std::fs::write(&script, "til 100000\n").unwrap();
    let file_mode = Command::new(BIN)
        .arg(&script)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (stderr, status) = close_after_five_bytes(file_mode);
    std::fs::remove_file(&script).unwrap();
    assert_quiet_exit(&stderr, status);

    let mut repl = Command::new(BIN)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = repl.stdin.take().unwrap();
    stdin.write_all(b"til 100000\nexit\n").unwrap();
    drop(stdin);
    let (stderr, status) = close_after_five_bytes(repl);
    assert_quiet_exit(&stderr, status);
}
