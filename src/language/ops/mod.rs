//! Verb kernels over `Value`s. The interpreter calls these; nothing else
//! knows how a verb treats atoms, vectors and lists.

mod arith;
pub(crate) mod cast;
mod compare;
mod drop;
mod fill;
pub(crate) mod find;
mod flat;
mod intdiv;
pub(crate) mod join;
mod minmax;
mod take;

use flat::Flat;

use crate::error::{QError, QResult};
use crate::language::apply::apply;
use crate::language::ast::Verb;
use crate::types::atom::Atom;
use crate::types::value::Value;

/// Apply a binary verb. Verbs without a kernel yet give `'nyi: <verb>`.
pub fn dyad(verb: Verb, left: &Value, right: &Value) -> QResult<Value> {
    limited(dyad_uncapped(verb, left, right)?)
}

/// A list a verb returns must respect the nesting and size caps (`Value::check_nesting`):
/// join and take can multiply a value that is within them.
fn limited(result: Value) -> QResult<Value> {
    if let Value::List(_) = result {
        result.check_nesting(0)?;
    }
    Ok(result)
}

fn dyad_uncapped(verb: Verb, left: &Value, right: &Value) -> QResult<Value> {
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
        Verb::Match => Ok(Value::Atom(Atom::Boolean(left == right))),
        Verb::Find => find::dyad(left, right),
        Verb::Fill => fill::dyad(left, right),
        Verb::Drop => drop::dyad(left, right),
        Verb::At => apply(left, std::slice::from_ref(right)),
        Verb::Cast => cast::dyad(left, right),
        _ => Err(QError::Nyi(verb.symbol().into())),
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

/// A kernel for a pair of atoms or vectors. `Copy` because `atomic` hands the same kernel to
/// every item it recurses into.
pub(super) trait Leaf: Fn(Flat, Flat) -> QResult<Value> + Copy {}
impl<F: Fn(Flat, Flat) -> QResult<Value> + Copy> Leaf for F {}

/// Extend a kernel over general lists: item-wise, recursing into nested lists.
/// `leaf` handles every pair of atoms and vectors.
pub(super) fn atomic<F: Leaf>(left: &Value, right: &Value, leaf: F) -> QResult<Value> {
    match (left, right) {
        (Value::Atom(a), Value::Atom(b)) => leaf(Flat::Atom(a), Flat::Atom(b)),
        (Value::Atom(a), Value::Vector(c)) => leaf(Flat::Atom(a), Flat::Col(c)),
        (Value::Vector(c), Value::Atom(b)) => leaf(Flat::Col(c), Flat::Atom(b)),
        // q checks lengths before element types
        (Value::Vector(c), Value::Vector(d)) if c.len() != d.len() => Err(QError::Length),
        (Value::Vector(c), Value::Vector(d)) => leaf(Flat::Col(c), Flat::Col(d)),
        (Value::List(l), Value::List(r)) => pairwise(l, r, leaf),
        // lengths first, so a mismatched vector is not split into atoms only to be refused
        (Value::List(l), Value::Vector(c)) if l.len() != c.len() => Err(QError::Length),
        (Value::Vector(c), Value::List(r)) if c.len() != r.len() => Err(QError::Length),
        (Value::List(l), Value::Vector(c)) => pairwise(l, &c.atoms(), leaf),
        (Value::Vector(c), Value::List(r)) => pairwise(&c.atoms(), r, leaf),
        (Value::List(l), Value::Atom(_)) => renormalised(l.iter().map(|x| atomic(x, right, leaf))),
        (Value::Atom(_), Value::List(r)) => renormalised(r.iter().map(|y| atomic(left, y, leaf))),
    }
}

/// The results of an item-wise pass, renormalised through `from_items`; the first error wins.
fn renormalised(results: impl Iterator<Item = QResult<Value>>) -> QResult<Value> {
    results.collect::<QResult<_>>().map(Value::from_items)
}

/// General path: item against item.
fn pairwise<F: Leaf>(l: &[Value], r: &[Value], leaf: F) -> QResult<Value> {
    if l.len() != r.len() {
        return Err(QError::Length);
    }
    renormalised(l.iter().zip(r).map(|(x, y)| atomic(x, y, leaf)))
}
