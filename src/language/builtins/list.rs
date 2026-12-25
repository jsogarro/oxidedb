use super::BuiltinDef;
use crate::error::{QError, QResult};
use crate::types::atom::Atom;
use crate::types::column::{Column, MAX_ELEMS};
use crate::types::value::Value;
use std::rc::Rc;

pub const DEFS: &[BuiltinDef] = &[
    BuiltinDef::new("first", 1, first),
    BuiltinDef::new("last", 1, last),
    BuiltinDef::new("reverse", 1, reverse),
    BuiltinDef::new("where", 1, where_),
    BuiltinDef::new("null", 1, null),
    BuiltinDef::new("not", 1, not),
    BuiltinDef::new("raze", 1, raze),
];

fn vector(c: Column) -> Value {
    Value::Vector(Rc::new(c))
}

fn bools(v: Vec<bool>) -> Value {
    vector(Column::Bool(v))
}

fn first(args: &[Value]) -> QResult<Value> {
    match &args[0] {
        Value::Atom(_) => Ok(args[0].clone()),
        Value::Vector(c) => Ok(Value::Atom(c.get(0))),
        Value::List(items) => items.first().cloned().ok_or_else(generic_null),
    }
}

fn last(args: &[Value]) -> QResult<Value> {
    match &args[0] {
        Value::Atom(_) => Ok(args[0].clone()),
        Value::Vector(c) => Ok(Value::Atom(c.get(c.len().saturating_sub(1)))),
        Value::List(items) => items.last().cloned().ok_or_else(generic_null),
    }
}

// q answers `first ()` with `::`; O has no value for it yet
fn generic_null() -> QError {
    QError::Nyi("generic null".into())
}

fn reverse(args: &[Value]) -> QResult<Value> {
    fn rev<T: Copy>(v: &[T]) -> Vec<T> {
        v.iter().rev().copied().collect()
    }
    Ok(match &args[0] {
        Value::Atom(_) => args[0].clone(),
        Value::Vector(c) => vector(match &**c {
            Column::Bool(v) => Column::Bool(rev(v)),
            Column::Long(v) => Column::Long(rev(v)),
            Column::Float(v) => Column::Float(rev(v)),
            Column::Char(v) => Column::Char(rev(v)),
            Column::Sym(v) => Column::Sym(rev(v)),
        }),
        Value::List(items) => Value::List(Rc::new(items.iter().rev().cloned().collect())),
    })
}

fn where_(args: &[Value]) -> QResult<Value> {
    match &args[0] {
        Value::Vector(c) => match &**c {
            Column::Bool(v) => expand(v.iter().map(|&b| i64::from(b))),
            Column::Long(v) => expand(v.iter().copied()),
            _ => Err(QError::Type),
        },
        // `()` is the empty list, which q treats as an empty count vector
        Value::List(items) if items.is_empty() => expand(std::iter::empty()),
        _ => Err(QError::Type),
    }
}

/// Each index repeated by its count. The counts are validated and totalled before anything is
/// allocated, so a huge count fails instead of exhausting memory.
fn expand(counts: impl Iterator<Item = i64> + Clone) -> QResult<Value> {
    // q 4.1 reports a negative count (and the long null) as 'limit; a total past the vector
    // cap is 'domain, as for every other length
    let repeats = counts
        .clone()
        .map(|n| usize::try_from(n).map_err(|_| QError::Limit("negative count".into())));
    let mut total = 0usize;
    for n in repeats {
        total = total.saturating_add(n?);
        if total > MAX_ELEMS {
            return Err(QError::Domain);
        }
    }
    let mut out = Vec::with_capacity(total);
    for (i, n) in (0i64..).zip(counts) {
        out.extend(std::iter::repeat_n(i, usize::try_from(n).unwrap_or(0)));
    }
    Ok(vector(Column::Long(out)))
}

fn null(args: &[Value]) -> QResult<Value> {
    atomic_test(&args[0], |a| Ok(a.is_null()))
}

fn not(args: &[Value]) -> QResult<Value> {
    not_value(&args[0])
}

fn not_value(v: &Value) -> QResult<Value> {
    Ok(match v {
        Value::Atom(a) => Value::Atom(Atom::Boolean(not_atom(a)?)),
        Value::Vector(c) => match &**c {
            // q 4.1 is 'type for symbol vectors (empty or not), unlike 'nyi for a symbol atom
            Column::Sym(_) => return Err(QError::Type),
            Column::Bool(v) => bools(v.iter().map(|&b| !b).collect()),
            Column::Long(v) => bools(v.iter().map(|&i| i == 0).collect()),
            Column::Float(v) => bools(v.iter().map(|&f| f == 0.0).collect()),
            Column::Char(v) => bools(v.iter().map(|&c| c == '\0').collect()),
        },
        Value::List(items) => Value::list_checked(
            items
                .iter()
                .map(not_value)
                .collect::<QResult<_>>()?,
        )?,
    })
}

fn not_atom(a: &Atom) -> QResult<bool> {
    match a {
        Atom::Boolean(b) => Ok(!b),
        Atom::Integer(i) => Ok(*i == 0),
        Atom::Float(f) => Ok(*f == 0.0),
        Atom::Character(c) => Ok(*c == '\0'),
        // q 4.1 is 'nyi on symbol atoms; temporals have no literal in O yet
        Atom::Symbol(_)
        | Atom::Date(_)
        | Atom::Time(_)
        | Atom::Timestamp(_)
        | Atom::NullDate
        | Atom::NullTime
        | Atom::NullTimestamp => Err(QError::Nyi("not on this type".into())),
    }
}

/// Apply a boolean test to every atom, keeping the shape of `v`.
fn atomic_test(v: &Value, test: fn(&Atom) -> QResult<bool>) -> QResult<Value> {
    Ok(match v {
        Value::Atom(a) => Value::Atom(Atom::Boolean(test(a)?)),
        Value::Vector(c) => bools(
            (0..c.len())
                .map(|i| test(&c.get(i)))
                .collect::<QResult<_>>()?,
        ),
        Value::List(items) => Value::list_checked(
            items
                .iter()
                .map(|item| atomic_test(item, test))
                .collect::<QResult<_>>()?,
        )?,
    })
}

fn raze(args: &[Value]) -> QResult<Value> {
    let items = match &args[0] {
        Value::List(items) => items,
        Value::Vector(_) => return Ok(args[0].clone()),
        Value::Atom(_) => return Value::list_checked(vec![args[0].clone()]),
    };
    let mut out = Vec::new();
    for item in items.iter() {
        match item {
            Value::Atom(_) => out.push(item.clone()),
            Value::Vector(c) => out.extend(c.atoms()),
            Value::List(inner) => out.extend(inner.iter().cloned()),
        }
    }
    if out.is_empty() {
        if let Some(empty_vec) = items.iter().find(|v| matches!(v, Value::Vector(_))) {
            return Ok(empty_vec.clone());
        }
    }
    Value::list_checked(out)
}
