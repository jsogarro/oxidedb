//! `v[i]`, `v i` and the value of `v[i]:x` obey the depth and size caps.
use oxidedb::{Interpreter, QError};

/// Runs `lines` on a 64 MB thread so a stack-overflow regression fails the test instead of
/// depending on the harness thread size. Returns the last line's result (displayed only when
/// small: an oversized value would take forever to print) and whether `l` is the same after it
/// as before.
fn run(lines: &[impl AsRef<str>]) -> (Result<String, QError>, bool) {
    let lines: Vec<String> = lines.iter().map(|s| s.as_ref().to_string()).collect();
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let mut i = Interpreter::new();
            let (last, setup) = lines.split_last().unwrap();
            for l in setup {
                i.eval_line(l).unwrap();
            }
            let before = i.eval_line("l").unwrap().unwrap();
            let result = i.eval_line(last).map(|v| match v {
                Some(v) if v.logical_size() < 100 => v.to_string(),
                _ => String::new(),
            });
            let after = i.eval_line("l").unwrap().unwrap();
            (result, before == after)
        })
        .unwrap()
        .join()
        .expect("thread panicked")
}

fn is_limit(r: &Result<String, QError>) -> bool {
    matches!(r, Err(QError::Limit(_)))
}

#[test]
fn repeated_positions_past_the_size_cap_are_a_limit() {
    // `l` holds a 500,001-item list, so indexing it a million times repeats that item.
    let (result, _) = run(&[
        "m:(250000#1),250000#`a",
        "l:1,`a",
        "l[0]:m",
        "i:1000000#0",
        "y:l[i]",
    ]);
    assert!(is_limit(&result));
}

#[test]
fn nested_index_past_the_depth_cap_is_a_limit() {
    let mut src = vec!["l:0,1b".to_string()];
    src.extend((0..62).map(|_| "l[0]:l".to_string()));
    src.push("y:l[l]".to_string());
    assert!(is_limit(&run(&src).0));
}

#[test]
fn index_assign_whose_value_passes_the_size_cap_is_a_limit_and_leaves_the_list() {
    // 1,000 writes to position 0, the last a 5,000-item list: `l` stays small, but the
    // statement's value reads position 0 back 1,000 times.
    let (result, unchanged) = run(&[
        "b:(2500#1),2500#`a",
        "x:(999#1),enlist b",
        "l:(1;`a)",
        "i:1000#0",
        "l[i]:x",
    ]);
    assert!(is_limit(&result));
    assert!(unchanged);
}

#[test]
fn small_index_still_succeeds() {
    let (result, _) = run(&["l:(1;`a)", "l[0 1 0 1]"]);
    assert_eq!(result.unwrap(), "1\n`a\n1\n`a");
}

#[test]
fn index_assign_whose_read_back_is_a_vector_obeys_the_vector_cap() {
    // broadcast atom into repeated positions: read-back is a typed long vector of 1,000,000 items
    let (result, unchanged) = run(&["l:(1;`a)", "count l[1000000#0]:7"]);
    assert_eq!(result.as_deref(), Ok("1000000"));
    assert!(!unchanged);

    // pairwise typed vector into repeated positions: read-back is still a typed long vector
    let (result, unchanged) = run(&["l:(1;`a)", "v:til 1000000", "count l[1000000#0]:v"]);
    assert_eq!(result.as_deref(), Ok("1000000"));
    assert!(!unchanged);

    // broadcast of a temporal atom (no column type) reads back as a general list -> still 'limit
    let mut i = Interpreter::new();
    i.eval_line("l:(1;`a)").unwrap();
    let before = i.get("l").cloned().unwrap();
    let date = chrono::NaiveDate::from_ymd_opt(2024, 1, 2).unwrap();
    i.set(
        "d",
        oxidedb::types::value::Value::Atom(oxidedb::types::atom::Atom::Date(date)),
    );
    assert!(matches!(
        i.eval_line("l[1000000#0]:d"),
        Err(QError::Limit(_))
    ));
    assert_eq!(i.get("l"), Some(&before));
}
