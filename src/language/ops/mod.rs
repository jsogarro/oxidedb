//! Verb kernels over `Value`s. The interpreter calls these; nothing else
//! knows how a verb treats atoms, vectors and lists.

mod arith;
pub(crate) mod cast;
mod compare;
mod drop;
mod fill;
pub(crate) mod find;
mod intdiv;
mod join;
mod matching;
mod minmax;
mod take;

use crate::error::{QError, QResult};
use crate::language::ast::Verb;
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;

/// Apply a binary verb. Verbs without a kernel yet give `'nyi: <verb>`.
pub fn dyad(verb: Verb, left: &Value, right: &Value) -> QResult<Value> {
    limited(dyad_unchecked(verb, left, right)?)
}

/// A list a verb returns must respect the nesting and size caps (`Value::check_nesting`):
/// join and take can multiply a value that is within them.
fn limited(result: Value) -> QResult<Value> {
    if let Value::List(_) = result {
        result.check_nesting(0)?;
    }
    Ok(result)
}

fn dyad_unchecked(verb: Verb, left: &Value, right: &Value) -> QResult<Value> {
    match verb {
        Verb::Add | Verb::Subtract | Verb::Multiply | Verb::Divide => {
            arith::dyad(verb, left, right)
        }
        Verb::Equal
        | Verb::NotEqual
        | Verb::Less
        | Verb::LessEqual
        | Verb::Greater
        | Verb::GreaterEqual => compare::dyad(verb, left, right),
        Verb::Or | Verb::And => minmax::dyad(verb, left, right),
        Verb::Take => take::dyad(left, right),
        Verb::Join => join::dyad(left, right),
        Verb::Match => Ok(matching::dyad(left, right)),
        Verb::Find => find::dyad(left, right),
        Verb::Fill => fill::dyad(left, right),
        Verb::Drop => drop::dyad(left, right),
        Verb::At => crate::language::apply::apply(left, std::slice::from_ref(right)),
        Verb::Cast => cast::dyad(left, right),
        _ => Err(QError::Nyi(verb.symbol().into())),
    }
}

/// Long null is the i64::MIN sentinel; as a float it is NaN.
pub(super) fn long_to_float(n: i64) -> f64 {
    if n == i64::MIN {
        f64::NAN
    } else {
        n as f64
    }
}

/// Unary minus, atomic like the arithmetic verbs.
pub fn monad_neg(v: &Value) -> QResult<Value> {
    limited(arith::neg(v)?)
}

/// `x div y`, atomic like the arithmetic verbs.
pub fn div(left: &Value, right: &Value) -> QResult<Value> {
    limited(intdiv::div(left, right)?)
}

/// `x mod y`, atomic like the arithmetic verbs.
pub fn modulo(left: &Value, right: &Value) -> QResult<Value> {
    limited(intdiv::modulo(left, right)?)
}

/// An operand that is not a general list.
#[derive(Clone, Copy)]
pub(super) enum Flat<'a> {
    Atom(&'a Atom),
    Col(&'a Column),
}

fn elements(c: &Column) -> Vec<Value> {
    (0..c.len()).map(|i| Value::Atom(c.get(i))).collect()
}

/// General path: item against item, renormalised through `from_items`.
fn pairwise(verb: Verb, l: &[Value], r: &[Value], leaf: Leaf) -> QResult<Value> {
    if l.len() != r.len() {
        return Err(QError::Length);
    }
    let out = l.iter().zip(r).map(|(x, y)| atomic(verb, x, y, leaf));
    out.collect::<QResult<_>>().map(Value::from_items)
}

pub(super) type Leaf = fn(Verb, Flat, Flat) -> QResult<Value>;

/// Extend a kernel over general lists: item-wise, recursing into nested lists.
/// `leaf` handles every pair of atoms and vectors.
pub(super) fn atomic(verb: Verb, left: &Value, right: &Value, leaf: Leaf) -> QResult<Value> {
    match (left, right) {
        (Value::Atom(a), Value::Atom(b)) => leaf(verb, Flat::Atom(a), Flat::Atom(b)),
        (Value::Atom(a), Value::Vector(c)) => leaf(verb, Flat::Atom(a), Flat::Col(c)),
        (Value::Vector(c), Value::Atom(b)) => leaf(verb, Flat::Col(c), Flat::Atom(b)),
        // q checks lengths before element types
        (Value::Vector(c), Value::Vector(d)) if c.len() != d.len() => Err(QError::Length),
        (Value::Vector(c), Value::Vector(d)) => leaf(verb, Flat::Col(c), Flat::Col(d)),
        (Value::List(l), Value::List(r)) => pairwise(verb, l, r, leaf),
        // lengths first, so a mismatched vector is not split into atoms only to be refused
        (Value::List(l), Value::Vector(c)) if l.len() != c.len() => Err(QError::Length),
        (Value::Vector(c), Value::List(r)) if c.len() != r.len() => Err(QError::Length),
        (Value::List(l), Value::Vector(c)) => pairwise(verb, l, &elements(c), leaf),
        (Value::Vector(c), Value::List(r)) => pairwise(verb, &elements(c), r, leaf),
        (Value::List(l), Value::Atom(_)) => {
            let out = l.iter().map(|x| atomic(verb, x, right, leaf));
            out.collect::<QResult<_>>().map(Value::from_items)
        }
        (Value::Atom(_), Value::List(r)) => {
            let out = r.iter().map(|y| atomic(verb, left, y, leaf));
            out.collect::<QResult<_>>().map(Value::from_items)
        }
    }
}
