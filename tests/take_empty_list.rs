//! `n#()` builds `n` empty lists. The count was checked against q 4.1 (`count 1000#()` is 1000);
//! the `'domain` past 10 000 000 is O's own `MAX_ELEMS` cap, which q does not have.
use oxidedb::language::ast::Verb;
use oxidedb::language::ops::dyad;
use oxidedb::{Atom, QError, Value};

fn take_empty(n: i64) -> Result<Value, QError> {
    dyad(
        Verb::Take,
        &Value::Atom(Atom::Integer(n)),
        &Value::List(Default::default()),
    )
}

#[test]
fn takes_every_requested_item_from_the_empty_list() {
    let Ok(Value::List(items)) = take_empty(1000) else {
        panic!("1000#() is a general list")
    };
    assert_eq!(items.len(), 1000);
}

#[test]
fn takes_past_the_element_cap_are_a_domain_error() {
    assert_eq!(take_empty(10_000_001), Err(QError::Domain));
}
