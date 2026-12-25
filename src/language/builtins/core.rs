use super::BuiltinDef;
use crate::error::{QError, QResult};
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
    Ok(Value::Atom(Atom::Integer(n as i64)))
}

fn neg(args: &[Value]) -> QResult<Value> {
    ops::monad_neg(&args[0])
}

// an atom becomes a one-item vector, anything else a one-item general list
fn enlist(args: &[Value]) -> QResult<Value> {
    Value::list_checked(vec![args[0].clone()])
}
