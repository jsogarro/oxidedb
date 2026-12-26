//! A list equals itself without a walk through its nesting, so a list whose two halves share the
//! one list below, 40 levels deep, compares in an instant instead of through 2^40 paths.
use oxidedb::{Atom, Value};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn a_list_with_exponentially_many_shared_paths_equals_its_clone() {
    let (tx, rx) = mpsc::channel();
    // built on the thread because `Rc` is not `Send`; the thread is left behind if the
    // comparison does not return
    std::thread::spawn(move || {
        let mut v = Value::Atom(Atom::Integer(1));
        for _ in 0..40 {
            v = Value::List(Rc::new(vec![v.clone(), v]));
        }
        tx.send(v == v.clone())
    });
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(true));
}
