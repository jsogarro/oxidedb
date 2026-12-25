//! `= <> < <= > >=` over atoms, vectors and general lists, atomic like the
//! arithmetic verbs. Results are booleans (a `Bool` column for vectors).
//! Numbers (bool, long, float) compare by value; null equals null and sorts
//! lowest; symbols and characters compare among themselves.

use super::atomic;
use super::flat::{at, compare_items, kind, result_len, Flat};
use crate::error::{QError, QResult};
use crate::language::ast::Verb;
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;
use std::cmp::Ordering;
use std::rc::Rc;

fn holds(verb: Verb, o: Ordering) -> bool {
    match verb {
        Verb::Equal => o == Ordering::Equal,
        Verb::NotEqual => o != Ordering::Equal,
        Verb::Less => o == Ordering::Less,
        Verb::LessEqual => o != Ordering::Greater,
        Verb::Greater => o == Ordering::Greater,
        Verb::GreaterEqual => o != Ordering::Less,
        _ => unreachable!("not a comparison verb"),
    }
}

pub fn dyad(verb: Verb, left: &Value, right: &Value) -> QResult<Value> {
    atomic(left, right, |l, r| flat(verb, l, r))
}

fn flat(verb: Verb, left: Flat, right: Flat) -> QResult<Value> {
    if kind(&left)? != kind(&right)? {
        return Err(QError::Type);
    }
    let cmp = |i| Ok(holds(verb, compare_items(at(&left, i)?, at(&right, i)?)));
    let Some(n) = result_len(&left, &right)? else {
        return cmp(0).map(|t| Value::Atom(Atom::Boolean(t)));
    };
    let out = (0..n).map(cmp).collect::<QResult<_>>()?;
    Ok(Value::Vector(Rc::new(Column::Bool(out))))
}
