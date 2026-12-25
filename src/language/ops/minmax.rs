//! `|` (max) and `&` (min) over atoms, vectors and general lists, atomic like the
//! arithmetic verbs. Numbers order as in `compare` (null lowest); the result type is
//! the wider operand type, and bool with bool stays bool. Symbols are `'type`.

use super::compare::{at, count, kind, order, Item, Kind};
use super::{atomic, long_to_float, Flat};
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
    atomic(verb, left, right, flat)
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
            Verb::Or => order(a, b) != Ordering::Less,
            _ => order(a, b) != Ordering::Greater,
        };
        Ok(if first_wins { a } else { b })
    };
    match count(&left, &right)? {
        None => Ok(Value::Atom(atom(ty, pick(0)?))),
        Some(n) => {
            let items = (0..n).map(pick).collect::<QResult<Vec<_>>>()?;
            Ok(Value::Vector(Rc::new(column(ty, &items))))
        }
    }
}

fn long(it: Item) -> i64 {
    match it {
        Item::Long(n) => n,
        _ => unreachable!("a long result holds only long items"),
    }
}

fn float(it: Item) -> f64 {
    match it {
        Item::Long(n) => long_to_float(n),
        Item::Float(x) => x,
        _ => unreachable!("a float result holds only numbers"),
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
        Out::Bool => Atom::Boolean(long(it) != 0),
        Out::Long => Atom::Integer(long(it)),
        Out::Float => Atom::Float(float(it)),
        Out::Char => Atom::Character(character(it)),
    }
}

fn column(ty: Out, items: &[Item]) -> Column {
    match ty {
        Out::Bool => Column::Bool(items.iter().map(|&i| long(i) != 0).collect()),
        Out::Long => Column::Long(items.iter().map(|&i| long(i)).collect()),
        Out::Float => Column::Float(items.iter().map(|&i| float(i)).collect()),
        Out::Char => Column::Char(items.iter().map(|&i| character(i)).collect()),
    }
}
