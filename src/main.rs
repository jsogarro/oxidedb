use anyhow::Result;
use colored::*;
use oxidedb::repl::{on_interpreter_thread, say, warn, Repl};
use std::env;

fn main() -> Result<()> {
    on_interpreter_thread(run)?
}

fn run() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    if args.len() > 1 {
        // File execution mode
        let filename = &args[1];
        // Banner goes to stderr so stdout carries only results.
        warn(format!(
            "{} {}",
            "OxideDB - Executing".green().bold(),
            filename
        ));

        let mut repl = Repl::new();
        if let Err(e) = repl.run_file(filename) {
            warn(format!("{e:#}"));
            std::process::exit(1);
        }
        Ok(())
    } else {
        // Interactive REPL mode
        let banner = "OxideDB - A Q-inspired columnar database".green().bold();
        if !say(banner)? || !say("Type 'exit', 'quit', or '\\\\' to exit\n")? {
            return Ok(());
        }

        let mut repl = Repl::new();
        if let Err(e) = repl.run() {
            warn(format!("{e:#}"));
            std::process::exit(1);
        }
        Ok(())
    }
}
