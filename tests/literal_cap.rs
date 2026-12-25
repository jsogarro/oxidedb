//! A literal vector past `MAX_ELEMS` is refused with the `'domain` every other producer gives,
//! so `count x` and `x,0` agree on what a vector may hold.

use oxidedb::{Interpreter, QError};

const OVER: usize = 10_000_001;

fn eval_on_big_stack(line: String) -> Result<Option<String>, QError> {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            Interpreter::new()
                .eval_line(&line)
                .map(|v| v.map(|v| v.to_string()))
        })
        .unwrap()
        .join()
        .unwrap()
}

fn refused(kind: &str, line: String) {
    let err = match eval_on_big_stack(line) {
        Err(err) => err,
        Ok(val) => panic!("{kind}: expected a literal past the cap, got {val:?}"),
    };
    assert!(matches!(err, QError::Domain), "{kind}: {err:?}");
}

#[test]
fn literal_vectors_past_the_cap_are_domain() {
    // Run sequentially so the five 10M-element sources are not live in memory together.
    type Case = (&'static str, fn() -> String);
    let cases: [Case; 5] = [
        ("long", || format!("count {}", vec!["1"; OVER].join(" "))),
        ("float", || format!("count {}", vec!["1.5"; OVER].join(" "))),
        ("string", || format!("count \"{}\"", "a".repeat(OVER))),
        ("boolean", || format!("count {}b", "1".repeat(OVER))),
        ("symbol", || format!("count {}", "`a".repeat(OVER))),
    ];
    for (kind, build) in cases {
        refused(kind, build());
    }
}
