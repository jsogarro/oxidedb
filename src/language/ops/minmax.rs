//! `|` (max) and `&` (min) over atoms, vectors and general lists, atomic like the
//! arithmetic verbs. Numbers order as in `compare` (null lowest); the result type is
//! the wider operand type, and bool with bool stays bool. Symbols are `'type`.

use super::atomic;
use super::flat::{at, collect_to, compare_items, kind, result_len, Flat, Item, Kind};
use crate::error::{QError, QResult};
use crate::language::ast::Verb;
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;
use std::cmp::Ordering;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
enum Out {
    Bool,
    Long,
    Float,
    Char,
}

fn out_type(f: &Flat) -> Out {
    match f {
        Flat::Atom(Atom::Boolean(_)) | Flat::Col(Column::Bool(_)) => Out::Bool,
        Flat::Atom(Atom::Float(_)) | Flat::Col(Column::Float(_)) => Out::Float,
        Flat::Atom(Atom::Character(_)) | Flat::Col(Column::Char(_)) => Out::Char,
        _ => Out::Long,
    }
}

fn result_type(a: Out, b: Out) -> Out {
    match (a, b) {
        (Out::Float, _) | (_, Out::Float) => Out::Float,
        (Out::Long, _) | (_, Out::Long) => Out::Long,
        _ => a,
    }
}

pub fn dyad(verb: Verb, left: &Value, right: &Value) -> QResult<Value> {
    atomic(left, right, |l, r| flat(verb, l, r))
}

fn flat(verb: Verb, left: Flat, right: Flat) -> QResult<Value> {
    // symbols have no max or min, and a char only meets a char
    let k = kind(&left)?;
    if k != kind(&right)? || k == Kind::Sym {
        return Err(QError::Type);
    }
    let ty = result_type(out_type(&left), out_type(&right));
    let pick = |i| -> QResult<Item> {
        let (a, b) = (at(&left, i)?, at(&right, i)?);
        let first_wins = match verb {
            Verb::Or => compare_items(a, b) != Ordering::Less,
            _ => compare_items(a, b) != Ordering::Greater,
        };
        Ok(if first_wins { a } else { b })
    };
    match result_len(&left, &right)? {
        None => Ok(Value::Atom(atom(ty, pick(0)?))),
        Some(n) => Ok(Value::Vector(Rc::new(column(ty, n, pick)?))),
    }
}

fn character(it: Item) -> char {
    match it {
        Item::Char(c) => c,
        _ => unreachable!("a char result holds only chars"),
    }
}

fn atom(ty: Out, it: Item) -> Atom {
    match ty {
        Out::Bool => Atom::Boolean(it.as_long() != 0),
        Out::Long => Atom::Integer(it.as_long()),
        Out::Float => Atom::Float(it.as_float()),
        Out::Char => Atom::Character(character(it)),
    }
}

fn column(ty: Out, n: usize, pick: impl Fn(usize) -> QResult<Item>) -> QResult<Column> {
    Ok(match ty {
        Out::Bool => Column::Bool(collect_to(n, |i| Ok(pick(i)?.as_long() != 0))?),
        Out::Long => Column::Long(collect_to(n, |i| Ok(pick(i)?.as_long()))?),
        Out::Float => Column::Float(collect_to(n, |i| Ok(pick(i)?.as_float()))?),
        Out::Char => Column::Char(collect_to(n, |i| Ok(character(pick(i)?)))?),
    })
}
