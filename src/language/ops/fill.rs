//! `x^y`: `y` with its nulls replaced by `x`, atomic like the arithmetic verbs. A long meets a
//! float as a float; any other mix of types is `'type`. q has no vector-by-atom fill (`'nyi`).

use super::{atomic, long_to_float, Flat};
use crate::error::{QError, QResult};
use crate::language::ast::Verb;
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;
use std::rc::Rc;

pub fn dyad(left: &Value, right: &Value) -> QResult<Value> {
    atomic(Verb::Fill, left, right, leaf)
}

fn leaf(verb: Verb, x: Flat, y: Flat) -> QResult<Value> {
    match (x, y) {
        (Flat::Atom(a), Flat::Atom(b)) => fill(a, b).map(Value::Atom),
        (Flat::Atom(a), Flat::Col(c)) => {
            items(c, c.len(), matches!(a, Atom::Float(_)), |i| fill(a, &c.get(i)))
        }
        (Flat::Col(c), Flat::Col(d)) => {
            let float = matches!(c, Column::Float(_));
            items(d, c.len(), float, |i| fill(&c.get(i), &d.get(i)))
        }
        (Flat::Col(_), Flat::Atom(_)) => Err(QError::Nyi(verb.symbol().into())),
    }
}

/// The filled items as a vector; an empty result has `like`'s type, or float when the left
/// operand is a float and `like` a long.
fn items(
    like: &Column,
    len: usize,
    left_is_float: bool,
    f: impl Fn(usize) -> QResult<Atom>,
) -> QResult<Value> {
    if len == 0 {
        let empty = match like {
            Column::Long(_) if left_is_float => Column::Float(Vec::new()),
            _ => like.clone(),
        };
        return Ok(Value::Vector(Rc::new(empty)));
    }
    let atoms = (0..len).map(|i| f(i).map(Value::Atom));
    atoms.collect::<QResult<_>>().map(Value::from_items)
}

fn fill(x: &Atom, y: &Atom) -> QResult<Atom> {
    let (x, y) = match (x, y) {
        (Atom::Integer(n), Atom::Float(_)) => (Atom::Float(long_to_float(*n)), y.clone()),
        (Atom::Float(_), Atom::Integer(n)) => (x.clone(), Atom::Float(long_to_float(*n))),
        _ if x.type_code() == y.type_code() => (x.clone(), y.clone()),
        _ => return Err(QError::Type),
    };
    Ok(if y.is_null() { x } else { y })
}
