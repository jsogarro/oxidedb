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

fn refused(line: String) {
    let err = eval_on_big_stack(line).expect_err("a literal past the cap");
    assert!(matches!(err, QError::Domain), "{err:?}");
}

#[test]
fn a_long_literal_past_the_cap_is_domain() {
    refused(format!("count {}", vec!["1"; OVER].join(" ")));
}

#[test]
fn a_float_literal_past_the_cap_is_domain() {
    refused(format!("count {}", vec!["1.5"; OVER].join(" ")));
}

#[test]
fn a_string_literal_past_the_cap_is_domain() {
    refused(format!("count \"{}\"", "a".repeat(OVER)));
}

#[test]
fn a_boolean_list_literal_past_the_cap_is_domain() {
    refused(format!("count {}b", "1".repeat(OVER)));
}

#[test]
fn a_symbol_list_literal_past_the_cap_is_domain() {
    refused(format!("count {}", "`a".repeat(OVER)));
}
