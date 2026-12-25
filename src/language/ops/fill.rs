//! `x^y`: `y` with its nulls replaced by `x`, atomic like the arithmetic verbs. A long meets a
//! float as a float; any other mix of types is `'type`. q has no vector-by-atom fill (`'nyi`).

use super::{atomic, long_to_float, Flat};
use crate::error::{QError, QResult};
use crate::language::ast::Verb;
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::sym::Sym;
use crate::types::value::Value;
use std::rc::Rc;

pub fn dyad(left: &Value, right: &Value) -> QResult<Value> {
    atomic(Verb::Fill, left, right, leaf)
}

fn leaf(verb: Verb, x: Flat, y: Flat) -> QResult<Value> {
    match (x, y) {
        (Flat::Atom(a), Flat::Atom(b)) => fill(a, b).map(Value::Atom),
        (Flat::Atom(a), Flat::Col(c)) if c.is_empty() => Ok(empty(matches!(a, Atom::Float(_)), c)),
        (Flat::Atom(a), Flat::Col(c)) => {
            let x = Column::from_atoms(std::slice::from_ref(a)).ok_or(QError::Type)?;
            vector(&x, c)
        }
        (Flat::Col(c), Flat::Col(d)) if d.is_empty() => Ok(empty(matches!(c, Column::Float(_)), d)),
        (Flat::Col(c), Flat::Col(d)) => vector(c, d),
        (Flat::Col(_), Flat::Atom(_)) => Err(QError::Nyi(verb.symbol().into())),
    }
}

/// An empty result has `like`'s type, or float when the left operand is a float and `like` a long.
fn empty(left_is_float: bool, like: &Column) -> Value {
    let column = match like {
        Column::Long(_) if left_is_float => Column::Float(Vec::new()),
        _ => like.clone(),
    };
    Value::Vector(Rc::new(column))
}

fn vector(fills: &Column, held: &Column) -> QResult<Value> {
    fill_columns(fills, held).map(|c| Value::Vector(Rc::new(c)))
}

/// `held` with each null replaced by the item of `fills` at its position (the only item of a
/// one-item `fills` serves every position); a long meets a float as a float.
fn fill_columns(fills: &Column, held: &Column) -> QResult<Column> {
    fn put<T: Copy>(held: &[T], fill: impl Fn(usize) -> T, is_null: impl Fn(T) -> bool) -> Vec<T> {
        let items = held.iter().enumerate();
        items
            .map(|(at, &item)| if is_null(item) { fill(at) } else { item })
            .collect()
    }
    let pos = |at: usize| if fills.len() == 1 { 0 } else { at };
    Ok(match (fills, held) {
        (Column::Long(f), Column::Long(h)) => {
            Column::Long(put(h, |at| f[pos(at)], |n| n == i64::MIN))
        }
        (Column::Long(f), Column::Float(h)) => {
            Column::Float(put(h, |at| long_to_float(f[pos(at)]), f64::is_nan))
        }
        (Column::Float(f), Column::Long(h)) => Column::Float(
            h.iter()
                .enumerate()
                .map(|(at, &n)| match long_to_float(n) {
                    item if item.is_nan() => f[pos(at)],
                    item => item,
                })
                .collect(),
        ),
        (Column::Float(f), Column::Float(h)) => Column::Float(put(h, |at| f[pos(at)], f64::is_nan)),
        (Column::Char(f), Column::Char(h)) => Column::Char(put(h, |at| f[pos(at)], |c| c == ' ')),
        (Column::Sym(f), Column::Sym(h)) => {
            Column::Sym(put(h, |at| f[pos(at)], |s| s == Sym::NULL))
        }
        (Column::Bool(_), Column::Bool(h)) => Column::Bool(h.clone()),
        _ => return Err(QError::Type),
    })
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
