use super::BuiltinDef;
use crate::error::QResult;
use crate::language::ast::Verb;
use crate::language::ops::{self, find};
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;
use std::rc::Rc;

pub const DEFS: &[BuiltinDef] = &[
    BuiltinDef {
        name: "distinct",
        arity: 1,
        call: distinct,
    },
    BuiltinDef {
        name: "in",
        arity: 2,
        call: in_,
    },
    BuiltinDef {
        name: "except",
        arity: 2,
        call: except,
    },
    BuiltinDef {
        name: "inter",
        arity: 2,
        call: inter,
    },
    BuiltinDef {
        name: "union",
        arity: 2,
        call: union,
    },
];

fn distinct(args: &[Value]) -> QResult<Value> {
    find::distinct(&args[0])
}

/// `in[x;y]`: whether each item of `x` is an item of `y`; one boolean for an atom `x`.
fn in_(args: &[Value]) -> QResult<Value> {
    let hits = find::membership(&args[1], &args[0])?;
    Ok(match &args[0] {
        Value::Atom(_) => Value::Atom(Atom::Boolean(hits[0])),
        _ => Value::Vector(Rc::new(Column::Bool(hits))),
    })
}

/// The items of `x` whose membership in `y` equals `wanted`.
fn filter(x: &Value, y: &Value, wanted: bool) -> QResult<Value> {
    find::not_atom(x)?;
    let hits = find::membership(y, x)?;
    let keep: Vec<usize> = (0..hits.len()).filter(|&i| hits[i] == wanted).collect();
    Ok(find::select(x, &keep))
}

fn except(args: &[Value]) -> QResult<Value> {
    filter(&args[0], &args[1], false)
}

fn inter(args: &[Value]) -> QResult<Value> {
    filter(&args[0], &args[1], true)
}

fn union(args: &[Value]) -> QResult<Value> {
    find::distinct(&ops::dyad(Verb::Join, &args[0], &args[1])?)
}
