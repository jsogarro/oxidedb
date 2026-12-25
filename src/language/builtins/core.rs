use super::BuiltinDef;
use crate::error::{QError, QResult};
use crate::language::ast::Verb;
use crate::language::ops;
use crate::types::atom::Atom;
use crate::types::column::{checked_len, Column};
use crate::types::value::Value;
use std::rc::Rc;

pub const DEFS: &[BuiltinDef] = &[
    BuiltinDef {
        name: "til",
        arity: 1,
        call: til,
    },
    BuiltinDef {
        name: "count",
        arity: 1,
        call: count,
    },
    BuiltinDef {
        name: "neg",
        arity: 1,
        call: neg,
    },
    BuiltinDef {
        name: "enlist",
        arity: 1,
        call: enlist,
    },
    BuiltinDef {
        name: "div",
        arity: 2,
        call: div,
    },
    BuiltinDef {
        name: "mod",
        arity: 2,
        call: modulo,
    },
    BuiltinDef {
        name: "within",
        arity: 2,
        call: within,
    },
];

fn til(args: &[Value]) -> QResult<Value> {
    // q accepts a boolean: `til 1b` is `,0`
    let n = match &args[0] {
        Value::Atom(Atom::Integer(n)) => *n,
        Value::Atom(Atom::Boolean(b)) => i64::from(*b),
        _ => return Err(QError::Type),
    };
    checked_len(n)?;
    Ok(Value::Vector(Rc::new(Column::Long((0..n).collect()))))
}

fn count(args: &[Value]) -> QResult<Value> {
    let n = match &args[0] {
        Value::Atom(_) => 1,
        Value::Vector(c) => c.len(),
        Value::List(items) => items.len(),
    };
    Ok(Value::Atom(Atom::Integer(
        i64::try_from(n).unwrap_or(i64::MAX),
    )))
}

fn neg(args: &[Value]) -> QResult<Value> {
    ops::monad_neg(&args[0])
}

// an atom becomes a one-item vector, anything else a one-item general list
fn enlist(args: &[Value]) -> QResult<Value> {
    Value::list_checked(vec![args[0].clone()])
}

fn div(args: &[Value]) -> QResult<Value> {
    ops::div(&args[0], &args[1])
}

fn modulo(args: &[Value]) -> QResult<Value> {
    ops::modulo(&args[0], &args[1])
}

/// The two bounds of `within`: `'length` unless exactly two, `'type` for an atom.
fn bounds(y: &Value) -> QResult<(Value, Value)> {
    match y {
        Value::Atom(_) => Err(QError::Type),
        Value::Vector(c) if c.len() == 2 => Ok((Value::Atom(c.get(0)), Value::Atom(c.get(1)))),
        Value::List(items) if items.len() == 2 => Ok((items[0].clone(), items[1].clone())),
        _ => Err(QError::Length),
    }
}

/// `x within (lo;hi)`: `lo <= x` and `x <= hi`, atomic over `x`.
fn within(args: &[Value]) -> QResult<Value> {
    let (lo, hi) = bounds(&args[1])?;
    let above = ops::dyad(Verb::GreaterEqual, &args[0], &lo)?;
    let below = ops::dyad(Verb::LessEqual, &args[0], &hi)?;
    ops::dyad(Verb::And, &above, &below)
}
