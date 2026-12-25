//! `x^y`: `y` with its nulls replaced by `x`, atomic like the arithmetic verbs. A long meets a
//! float as a float; any other mix of types is `'type`. q has no list-by-atom fill (`'nyi`).

use super::atomic;
use super::flat::{long_to_float, Flat};
use crate::error::{QError, QResult};
use crate::language::ast::Verb;
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::sym::Sym;
use crate::types::value::Value;
use std::rc::Rc;

pub fn dyad(left: &Value, right: &Value) -> QResult<Value> {
    match (left, right) {
        (Value::List(_) | Value::Vector(_), Value::Atom(_)) => {
            Err(QError::Nyi(Verb::Fill.symbol().into()))
        }
        (Value::Atom(_), Value::List(r)) => r
            .iter()
            .map(|y| dyad(left, y))
            .collect::<QResult<_>>()
            .map(Value::from_items),
        (Value::List(l), Value::List(r)) => pairwise(l, r),
        (Value::List(l), Value::Vector(c)) if l.len() != c.len() => Err(QError::Length),
        (Value::Vector(c), Value::List(r)) if c.len() != r.len() => Err(QError::Length),
        (Value::List(l), Value::Vector(c)) => pairwise(l, &c.atoms()),
        (Value::Vector(c), Value::List(r)) => pairwise(&c.atoms(), r),
        _ => atomic(left, right, leaf),
    }
}

fn pairwise(l: &[Value], r: &[Value]) -> QResult<Value> {
    if l.len() != r.len() {
        return Err(QError::Length);
    }
    l.iter()
        .zip(r)
        .map(|(x, y)| dyad(x, y))
        .collect::<QResult<_>>()
        .map(Value::from_items)
}

fn leaf(x: Flat, y: Flat) -> QResult<Value> {
    match (x, y) {
        (Flat::Atom(a), Flat::Atom(b)) => fill(a, b).map(Value::Atom),
        (Flat::Atom(a), Flat::Col(c)) => {
            let x = Column::from_atoms(std::slice::from_ref(a)).ok_or(QError::Type)?;
            vector(&x, c)
        }
        (Flat::Col(c), Flat::Col(d)) => vector(c, d),
        (Flat::Col(_), Flat::Atom(_)) => Err(QError::Nyi(Verb::Fill.symbol().into())),
    }
}

/// An empty `held` is not filled, but its types are still checked: a symbol meets only a symbol,
/// a character meeting a boolean, long or float gives an empty char vector, and a boolean, long
/// or float meets another of the three as the wider of the two.
fn empty(fills: &Column, held: &Column) -> QResult<Column> {
    Ok(match (fills, held) {
        (Column::Sym(_), Column::Sym(_)) => held.clone(),
        (Column::Sym(_), _) | (_, Column::Sym(_)) => return Err(QError::Type),
        (Column::Char(_), Column::Bool(_) | Column::Long(_) | Column::Float(_)) => {
            Column::Char(Vec::new())
        }
        (Column::Long(_), Column::Bool(_)) => Column::Long(Vec::new()),
        (Column::Float(_), Column::Bool(_) | Column::Long(_)) => Column::Float(Vec::new()),
        _ => held.clone(),
    })
}

fn vector(fills: &Column, held: &Column) -> QResult<Value> {
    let column = if held.is_empty() {
        empty(fills, held)?
    } else {
        fill_columns(fills, held)?
    };
    Ok(Value::Vector(Rc::new(column)))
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
