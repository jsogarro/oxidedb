use super::BuiltinDef;
use crate::error::QResult;
use crate::language::ast::Verb;
use crate::language::ops::{self, find, join};
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;
use std::rc::Rc;

pub const DEFS: &[BuiltinDef] = &[
    BuiltinDef::new("distinct", 1, distinct),
    BuiltinDef::new("in", 2, in_),
    BuiltinDef::new("except", 2, except),
    BuiltinDef::new("inter", 2, inter),
    BuiltinDef::new("union", 2, union),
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
    find::reject_atom(x)?;
    let hits = find::membership(y, x)?;
    if let Value::Vector(c) = x {
        return Ok(Value::Vector(Rc::new(c.filter_mask(&hits, wanted))));
    }
    // exact capacity avoids doubling `keep`, keeping peak heap under tests/peak_memory.rs
    let mut keep = Vec::with_capacity(hits.iter().filter(|&&h| h == wanted).count());
    keep.extend((0..hits.len()).filter(|&i| hits[i] == wanted));
    // release the mask before `select` clones the kept items (tests/peak_memory.rs)
    drop(hits);
    Ok(find::select(x, &keep))
}

fn except(args: &[Value]) -> QResult<Value> {
    filter(&args[0], &args[1], false)
}

fn inter(args: &[Value]) -> QResult<Value> {
    filter(&args[0], &args[1], true)
}

fn union(args: &[Value]) -> QResult<Value> {
    if let (Some(a), Some(b)) = (join::column(&args[0]), join::column(&args[1])) {
        if let Some(col) = find::distinct_pair(&a, &b) {
            return Ok(Value::Vector(Rc::new(col?)));
        }
    }
    find::distinct(&ops::dyad(Verb::Join, &args[0], &args[1])?)
}
