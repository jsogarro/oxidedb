use crate::error::{QError, QResult};
use crate::language::interpreter::Interpreter;
use crate::types::value::Value;
use anyhow::{Context, Result};
use rustyline::{error::ReadlineError, DefaultEditor};
use std::io::{self, BufRead, IsTerminal, Write};
use std::{ffi::OsString, fmt, fs, path::PathBuf};

/// Stack for the interpreter thread. `eval` and the AST drop recurse once per node and the
/// parser bounds the tree to 2,000 levels, which needs about 5 MB in a debug build and under 1 MB in
/// release; 64 MB leaves over 10x headroom for raising the limits. Address space is reserved, not committed.
const INTERPRETER_STACK: usize = 64 * 1024 * 1024;

/// Runs `f` on the interpreter thread and returns its result. The interpreter's values are `Rc`
/// (not `Send`), so `f` builds everything inside the thread. A panic in `f` resumes in the caller.
pub fn on_interpreter_thread<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> io::Result<T> {
    let worker = std::thread::Builder::new()
        .name("interpreter".into())
        .stack_size(INTERPRETER_STACK)
        .spawn(f)?;
    worker
        .join()
        .map_err(|panic| std::panic::resume_unwind(panic))
}

/// Prints one line to stdout. `Ok(false)` when the reader has gone away (`oxidedb x.o | head`),
/// which ends the session quietly as it does for any filter; other write errors are real.
pub fn say(line: impl fmt::Display) -> Result<bool> {
    match writeln!(io::stdout().lock(), "{line}") {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(false),
        Err(e) => Err(e).context("cannot write to stdout"),
    }
}

/// Prints one diagnostic line to stderr. A reader that has gone away, or any other write
/// failure, loses the line: there is nowhere left to report it, and `eprintln!` would panic.
pub fn warn(line: impl fmt::Display) {
    let _ = writeln!(io::stderr().lock(), "{line}");
}

/// Strips a leading UTF-8 byte-order mark, if present.
fn strip_bom(s: &str) -> &str {
    s.strip_prefix('\u{feff}').unwrap_or(s)
}

/// The `\\` command ends a session (interactive or script): `\\` alone or followed by
/// whitespace and anything (as in q). Glued text (`\\ls`) is a q system command instead.
fn is_exit_line(line: &str) -> bool {
    line.strip_prefix("\\\\")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

/// How the interactive loop responds to a `readline` error.
#[derive(Debug, PartialEq, Eq)]
enum ReadlineOutcome {
    Continue,
    Exit,
    Fail,
}

/// Ctrl-C cancels the line, Ctrl-D ends the session cleanly, and any other error fails it.
fn readline_outcome(err: &ReadlineError) -> ReadlineOutcome {
    match err {
        ReadlineError::Interrupted => ReadlineOutcome::Continue,
        ReadlineError::Eof => ReadlineOutcome::Exit,
        _ => ReadlineOutcome::Fail,
    }
}

pub struct Repl {
    editor: DefaultEditor,
    interpreter: Interpreter,
}

impl Default for Repl {
    fn default() -> Self {
        Self::new()
    }
}

impl Repl {
    pub fn new() -> Self {
        Self {
            editor: DefaultEditor::new().expect("Failed to create readline editor"),
            interpreter: Interpreter::new(),
        }
    }

    /// History file in the user's home directory, only for interactive sessions.
    fn history_path() -> Option<PathBuf> {
        if !std::io::stdin().is_terminal() {
            return None;
        }
        Self::history_path_from(std::env::var_os("HOME"), std::env::var_os("USERPROFILE"))
    }

    /// `$HOME`, else `%USERPROFILE%` (Windows); empty values count as unset,, plus `.oxidedb_history`.
    pub fn history_path_from(
        home: Option<OsString>,
        userprofile: Option<OsString>,
    ) -> Option<PathBuf> {
        home.filter(|h| !h.is_empty())
            .or(userprofile.filter(|u| !u.is_empty()))
            .map(|h| PathBuf::from(h).join(".oxidedb_history"))
    }

    /// Runs one input line; `Ok(false)` ends the session (exit command or closed stdout).
    fn handle_line(&mut self, raw: &str, record_history: bool) -> Result<bool> {
        let line = raw.trim();
        if line.is_empty() {
            return Ok(true);
        }
        if line == "exit" || line == "quit" || is_exit_line(line) {
            say("Goodbye!")?;
            return Ok(false);
        }
        if record_history {
            let _ = self.editor.add_history_entry(line);
        }
        match self.eval_line(line) {
            Ok(Some(result)) => say(result),
            Ok(None) => Ok(true),
            Err(e) => {
                warn(e);
                Ok(true)
            }
        }
    }

    /// Piped stdin bypasses the line editor so output never depends on `TERM`.
    fn run_piped(&mut self) -> Result<()> {
        self.run_piped_from(io::stdin().lock())
    }

    /// Reads piped input line by line from `reader`: invalid UTF-8 is a per-line error and
    /// the session continues; any underlying read error aborts the session.
    pub fn run_piped_from<R: BufRead>(&mut self, mut reader: R) -> Result<()> {
        let mut buf = Vec::new();
        let mut first = true;
        loop {
            buf.clear();
            let n = reader
                .read_until(b'\n', &mut buf)
                .context("cannot read stdin")?;
            if n == 0 {
                break;
            }
            if buf.ends_with(b"\n") {
                buf.pop();
                if buf.ends_with(b"\r") {
                    buf.pop();
                }
            }
            match std::str::from_utf8(&buf) {
                Ok(raw) => {
                    let line = if first { strip_bom(raw) } else { raw };
                    if !self.handle_line(line, false)? {
                        return Ok(());
                    }
                }
                Err(_) => warn(QError::parse("invalid UTF-8")),
            }
            first = false;
        }
        say("Goodbye!")?;
        Ok(())
    }

    pub fn run(&mut self) -> Result<()> {
        if !io::stdin().is_terminal() {
            return self.run_piped();
        }
        let history = Self::history_path();
        if let Some(p) = &history {
            let _ = self.editor.load_history(p); // missing file is fine
        }
        let status = loop {
            match self.editor.readline("oxidedb> ") {
                Ok(line) => match self.handle_line(&line, true) {
                    Ok(true) => {}
                    Ok(false) => break Ok(()),
                    Err(e) => break Err(e),
                },
                Err(err) => match readline_outcome(&err) {
                    ReadlineOutcome::Continue => {}
                    ReadlineOutcome::Exit => break say("Goodbye!").map(|_| ()),
                    ReadlineOutcome::Fail => break Err(err).context("cannot read stdin"),
                },
            }
        };
        if let Some(p) = &history {
            let _ = self.editor.save_history(p); // unwritable is fine
        }
        status
    }

    /// Runs a file, with q's script rules (columns matter: markers must start in column 0):
    /// a line of only `\\` or only `\` outside a block ends the script successfully; a line of
    /// only `/` opens a block comment and a line of only `\` closes it (blocks nest; one left
    /// open runs to the end of the file); block bodies are skipped unlexed. Trailing whitespace on
    /// a marker is ignored. The first failing line aborts with an error that wraps the
    /// `QError` in a `line N` context (printed as `line 3: 'type`, and
    /// recoverable with `downcast_ref::<QError>()`). The caller reports it once.
    pub fn run_file(&mut self, filename: &str) -> Result<()> {
        let content =
            fs::read_to_string(filename).with_context(|| format!("cannot read {filename}"))?;
        let content = strip_bom(&content);

        let mut block_depth = 0usize;
        for (line_num, raw) in content.lines().enumerate() {
            let marker = raw.trim_end_matches([' ', '\t', '\r']);
            match marker {
                "/" => {
                    block_depth += 1;
                    continue;
                }
                "\\" if block_depth > 0 => {
                    block_depth -= 1;
                    continue;
                }
                _ if block_depth > 0 => continue,
                "\\" => break,
                _ if is_exit_line(marker) => break,
                _ => {}
            }
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }

            let result = self
                .eval_line(line)
                .map_err(|e| anyhow::Error::new(e).context(format!("line {}", line_num + 1)))?;
            if let Some(result) = result {
                if !say(result)? {
                    break;
                }
            }
        }

        Ok(())
    }

    /// Evaluates one line; `None` for input with no tokens (e.g. a comment) and for `()`,
    /// which q prints as nothing at all (not even an empty line).
    pub fn eval_line(&mut self, input: &str) -> QResult<Option<String>> {
        if input.starts_with("\\\\") {
            return Err(QError::Nyi("system command".into()));
        }
        Ok(self
            .interpreter
            .eval_line(input)?
            .filter(|v| !matches!(v, Value::List(l) if l.is_empty()))
            .map(|v| v.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readline_error_outcome_distinguishes_eof_from_real_errors() {
        assert_eq!(
            readline_outcome(&ReadlineError::Interrupted),
            ReadlineOutcome::Continue
        );
        assert_eq!(readline_outcome(&ReadlineError::Eof), ReadlineOutcome::Exit);
        assert_eq!(
            readline_outcome(&ReadlineError::Io(std::io::Error::other("read failed"))),
            ReadlineOutcome::Fail
        );
    }
}
