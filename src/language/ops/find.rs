//! `x?y` and the membership machinery the set keywords share. Items match through
//! `Value: Eq`, hashed, so every lookup is O(1) instead of a scan.

use crate::error::{QError, QResult};
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The items of an operand; an atom is one item, a vector splits into atoms.
pub(crate) fn items(v: &Value) -> Vec<Value> {
    match v {
        Value::Atom(_) => vec![v.clone()],
        Value::Vector(c) => (0..c.len()).map(|i| Value::Atom(c.get(i))).collect(),
        Value::List(l) => l.to_vec(),
    }
}

/// The items of `needles` to look up in `haystack`, after q's type rule: a typed haystack
/// (an atom or a vector, even an empty one) only holds items of its own type, so any other needle is
/// `'type`; a general list matches any item.
pub(crate) fn needles(haystack: &Value, needles: &Value) -> QResult<Vec<Value>> {
    let typed = match haystack {
        Value::Atom(a) => Some(a.type_code()),
        Value::Vector(c) => Some(-c.type_code()),
        Value::List(_) => None,
    };
    let found = items(needles);
    if let Some(t) = typed {
        if !found
            .iter()
            .all(|n| matches!(n, Value::Atom(a) if a.type_code() == t))
        {
            return Err(QError::Type);
        }
    }
    // q matches a whole vector against the items of a list of lists, otherwise item-wise;
    // O cannot tell the two apart yet
    let nested =
        matches!(haystack, Value::List(l) if l.iter().any(|i| !matches!(i, Value::Atom(_))));
    if nested && matches!(needles, Value::Vector(_)) {
        return Err(QError::Nyi("a vector against a list of lists".into()));
    }
    Ok(found)
}

/// For each needle, whether `haystack` holds it.
pub(crate) fn membership(haystack: &Value, needle_values: &Value) -> QResult<Vec<bool>> {
    let found = needles(haystack, needle_values)?;
    let held = items(haystack);
    let set: HashSet<&Value> = held.iter().collect();
    Ok(found.iter().map(|n| set.contains(n)).collect())
}

/// `v` restricted to the items at `keep`, in order; a vector keeps its type even when empty.
pub(crate) fn select(v: &Value, keep: &[usize]) -> Value {
    if let Value::Vector(c) = v {
        let at: Vec<i64> = keep.iter().map(|&i| long(i)).collect();
        return Value::Vector(Rc::new(c.index(&at)));
    }
    let held = items(v);
    Value::from_items(keep.iter().map(|&i| held[i].clone()).collect())
}

/// Indices are below `MAX_ELEMS`, so the conversion cannot saturate.
fn long(i: usize) -> i64 {
    i64::try_from(i).unwrap_or(i64::MAX)
}

/// `'type` for an atom, which has no items to filter.
pub(crate) fn not_atom(v: &Value) -> QResult<()> {
    match v {
        Value::Atom(_) => Err(QError::Type),
        _ => Ok(()),
    }
}

pub(crate) fn distinct(v: &Value) -> QResult<Value> {
    not_atom(v)?;
    let held = items(v);
    let mut seen = HashSet::new();
    let keep: Vec<usize> = (0..held.len()).filter(|&i| seen.insert(&held[i])).collect();
    Ok(select(v, &keep))
}

/// `x?y`: the index of each item of `y` in `x`, or `count x` when absent.
pub(super) fn dyad(left: &Value, right: &Value) -> QResult<Value> {
    if let Value::Atom(_) = left {
        return Err(QError::Nyi("roll".into()));
    }
    let wanted = needles(left, right)?;
    let held = items(left);
    let mut first = HashMap::new();
    for (i, item) in held.iter().enumerate() {
        first.entry(item).or_insert(i);
    }
    let index = |n: &Value| first.get(n).copied().map_or_else(|| long(held.len()), long);
    Ok(match right {
        Value::Atom(_) => Value::Atom(Atom::Integer(index(&wanted[0]))),
        _ => Value::Vector(Rc::new(Column::Long(wanted.iter().map(index).collect()))),
    })
}
