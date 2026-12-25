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

fn vector(x: &Column, y: &Column) -> QResult<Value> {
    fill_columns(x, y).map(|c| Value::Vector(Rc::new(c)))
}

/// `y` with each null replaced by the item of `x` at its position (the only item of a
/// one-item `x` serves every position); a long meets a float as a float.
fn fill_columns(x: &Column, y: &Column) -> QResult<Column> {
    fn put<T: Copy>(y: &[T], x: impl Fn(usize) -> T, is_null: impl Fn(T) -> bool) -> Vec<T> {
        let filled = y.iter().enumerate();
        filled
            .map(|(i, &v)| if is_null(v) { x(i) } else { v })
            .collect()
    }
    let at = |i: usize| if x.len() == 1 { 0 } else { i };
    Ok(match (x, y) {
        (Column::Long(a), Column::Long(b)) => Column::Long(put(b, |i| a[at(i)], |n| n == i64::MIN)),
        (Column::Long(a), Column::Float(b)) => {
            Column::Float(put(b, |i| long_to_float(a[at(i)]), f64::is_nan))
        }
        (Column::Float(a), Column::Long(b)) => Column::Float(
            b.iter()
                .enumerate()
                .map(|(i, &n)| match long_to_float(n) {
                    v if v.is_nan() => a[at(i)],
                    v => v,
                })
                .collect(),
        ),
        (Column::Float(a), Column::Float(b)) => Column::Float(put(b, |i| a[at(i)], f64::is_nan)),
        (Column::Char(a), Column::Char(b)) => Column::Char(put(b, |i| a[at(i)], |c| c == ' ')),
        (Column::Sym(a), Column::Sym(b)) => Column::Sym(put(b, |i| a[at(i)], |s| s == Sym::NULL)),
        (Column::Bool(_), Column::Bool(b)) => Column::Bool(b.clone()),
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
