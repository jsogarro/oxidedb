//! The operand shape the leaf kernels share: an atom or a vector (`Flat`), read element by
//! element as an `Item`.

use crate::error::{QError, QResult};
use crate::types::atom::{float_order, Atom};
use crate::types::column::Column;
use crate::types::sym::Sym;
use std::cmp::Ordering;

/// Long null is the `i64::MIN` sentinel; as a float it is NaN.
pub(super) fn long_to_float(n: i64) -> f64 {
    if n == i64::MIN {
        f64::NAN
    } else {
        n as f64
    }
}

/// An operand that is not a general list.
#[derive(Clone, Copy)]
pub(in crate::language) enum Flat<'a> {
    Atom(&'a Atom),
    Col(&'a Column),
}

/// One comparable element. Longs stay exact; a float on either side makes both floats.
#[derive(Clone, Copy)]
pub(in crate::language) enum Item {
    Long(i64),
    Float(f64),
    Char(char),
    Sym(Sym),
}

/// Only elements of the same kind compare (bool, long and float are all numbers).
#[derive(PartialEq)]
pub(super) enum Kind {
    Number,
    Char,
    Sym,
}

fn item(a: &Atom) -> QResult<Item> {
    match a {
        Atom::Boolean(x) => Ok(Item::Long(i64::from(*x))),
        Atom::Integer(x) => Ok(Item::Long(*x)),
        Atom::Float(x) => Ok(Item::Float(*x)),
        Atom::Character(x) => Ok(Item::Char(*x)),
        Atom::Symbol(x) => Ok(Item::Sym(*x)),
        _ => Err(QError::Type),
    }
}

pub(super) fn kind(f: &Flat) -> QResult<Kind> {
    Ok(match f {
        Flat::Atom(a) => match item(a)? {
            Item::Long(_) | Item::Float(_) => Kind::Number,
            Item::Char(_) => Kind::Char,
            Item::Sym(_) => Kind::Sym,
        },
        Flat::Col(Column::Bool(_) | Column::Long(_) | Column::Float(_)) => Kind::Number,
        Flat::Col(Column::Char(_)) => Kind::Char,
        Flat::Col(Column::Sym(_)) => Kind::Sym,
    })
}

/// Element `i` of an operand; an atom is the same element at every `i`.
pub(in crate::language) fn at(f: &Flat, i: usize) -> QResult<Item> {
    match f {
        Flat::Atom(a) => item(a),
        Flat::Col(Column::Bool(v)) => Ok(Item::Long(i64::from(v[i]))),
        Flat::Col(Column::Long(v)) => Ok(Item::Long(v[i])),
        Flat::Col(Column::Float(v)) => Ok(Item::Float(v[i])),
        Flat::Col(Column::Char(v)) => Ok(Item::Char(v[i])),
        Flat::Col(Column::Sym(v)) => Ok(Item::Sym(v[i])),
    }
}

/// Order two elements of the same kind (the caller has checked the kinds).
pub(super) fn compare_items(a: Item, b: Item) -> Ordering {
    match (a, b) {
        (Item::Long(x), Item::Long(y)) => x.cmp(&y),
        (Item::Float(x), Item::Float(y)) => float_order(x, y),
        (Item::Long(x), Item::Float(y)) => float_order(long_to_float(x), y),
        (Item::Float(x), Item::Long(y)) => float_order(x, long_to_float(y)),
        (Item::Char(x), Item::Char(y)) => x.cmp(&y),
        // Symbols order by name; the null symbol is the empty name.
        // Equal symbols share an id, so no interner lookup is needed for `=` and `<>`.
        (Item::Sym(x), Item::Sym(y)) if x == y => Ordering::Equal,
        (Item::Sym(x), Item::Sym(y)) => x.as_str().cmp(y.as_str()),
        _ => unreachable!("operand kinds are checked before elements are ordered"),
    }
}

impl Item {
    /// The value of a long item; the caller has fixed the result type as long.
    pub(in crate::language) fn as_long(self) -> i64 {
        match self {
            Item::Long(n) => n,
            _ => unreachable!("a long result holds only long items"),
        }
    }

    /// The value of a number item as a float; a long null is NaN.
    pub(in crate::language) fn as_float(self) -> f64 {
        match self {
            Item::Long(n) => long_to_float(n),
            Item::Float(x) => x,
            _ => unreachable!("a float result holds only numbers"),
        }
    }
}

fn len(f: &Flat) -> Option<usize> {
    match f {
        Flat::Atom(_) => None,
        Flat::Col(c) => Some(c.len()),
    }
}

/// Result length of two operands: `None` for two atoms, a scalar side takes the other's length.
pub(in crate::language) fn result_len(left: &Flat, right: &Flat) -> QResult<Option<usize>> {
    match (len(left), len(right)) {
        (None, None) => Ok(None),
        (Some(n), None) | (None, Some(n)) => Ok(Some(n)),
        (Some(n), Some(m)) if n == m => Ok(Some(n)),
        (Some(_), Some(_)) => Err(QError::Length),
    }
}

/// `f(0)..f(n)` in a vector sized up front: collecting a fallible iterator would grow it by doubling.
pub(super) fn collect_to<T>(n: usize, f: impl Fn(usize) -> QResult<T>) -> QResult<Vec<T>> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(f(i)?);
    }
    Ok(out)
}
