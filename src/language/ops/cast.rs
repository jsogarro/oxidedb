//! `` `long$x ``, `` `float$x ``, `` `boolean$x `` and `` `$"str" ``: `$` with a symbol on the
//! left. A cast is atomic over lists. Only booleans, longs and floats convert; every other
//! source or target is `'nyi: cast`, where q casts it.

use super::flat::long_to_float;
use crate::error::{QError, QResult};
use crate::types::atom::Atom;
use crate::types::column::{checked_len, index_as_long, Column};
use crate::types::sym::Sym;
use crate::types::value::{Value, MAX_LOGICAL_ITEMS};
use std::borrow::Cow;
use std::rc::Rc;

#[derive(Clone, Copy)]
enum Target {
    Boolean,
    Long,
    Float,
}

pub fn dyad(left: &Value, right: &Value) -> QResult<Value> {
    match left {
        Value::Atom(Atom::Symbol(Sym::NULL)) => symbol_from_string(right),
        Value::Atom(Atom::Symbol(s)) => match s.as_str() {
            "boolean" => cast(Target::Boolean, right),
            "long" => cast(Target::Long, right),
            "float" => cast(Target::Float, right),
            _ => Err(QError::Nyi("cast".into())),
        },
        Value::Atom(Atom::Character(_)) => Err(QError::Nyi("cast".into())),
        _ => Err(QError::Type),
    }
}

fn cast(target: Target, v: &Value) -> QResult<Value> {
    match v {
        Value::Atom(a) => convert(target, a).map(Value::Atom),
        Value::Vector(c) => convert_column(target, c).map(Value::Vector),
        // q gives the typed empty list for `()`
        Value::List(items) if items.is_empty() => Ok(Value::Vector(Rc::new(empty(target)))),
        Value::List(items) => items
            .iter()
            .map(|x| cast(target, x))
            .collect::<QResult<_>>()
            .map(Value::from_items),
    }
}

fn empty(target: Target) -> Column {
    match target {
        Target::Boolean => Column::Bool(Vec::new()),
        Target::Long => Column::Long(Vec::new()),
        Target::Float => Column::Float(Vec::new()),
    }
}

/// The same conversions as [`convert`], over the column without an atom per element; a column
/// already of the target type is shared. An empty column of any type gives the empty column of
/// the target.
fn convert_column(target: Target, c: &Rc<Column>) -> QResult<Rc<Column>> {
    let column = match (target, &**c) {
        (Target::Boolean, Column::Bool(_))
        | (Target::Long, Column::Long(_))
        | (Target::Float, Column::Float(_)) => return Ok(Rc::clone(c)),
        (Target::Boolean, Column::Long(v)) => Column::Bool(v.iter().map(|&n| n != 0).collect()),
        (Target::Boolean, Column::Float(v)) => Column::Bool(v.iter().map(|&x| x != 0.0).collect()),
        (Target::Long, Column::Bool(v)) => Column::Long(v.iter().map(|&b| i64::from(b)).collect()),
        (Target::Long, Column::Float(v)) => {
            Column::Long(v.iter().map(|&x| round_to_long(x)).collect())
        }
        (Target::Float, Column::Bool(v)) => {
            Column::Float(v.iter().map(|&b| f64::from(u8::from(b))).collect())
        }
        (Target::Float, Column::Long(v)) => {
            Column::Float(v.iter().map(|&n| long_to_float(n)).collect())
        }
        _ if c.is_empty() => empty(target),
        _ => return Err(QError::Nyi("cast".into())),
    };
    Ok(Rc::new(column))
}

fn convert(target: Target, a: &Atom) -> QResult<Atom> {
    Ok(match (target, a) {
        (Target::Boolean, Atom::Boolean(b)) => Atom::Boolean(*b),
        // q has no boolean null: a null is non-zero
        (Target::Boolean, Atom::Integer(n)) => Atom::Boolean(*n != 0),
        (Target::Boolean, Atom::Float(x)) => Atom::Boolean(*x != 0.0),
        (Target::Long, Atom::Boolean(b)) => Atom::Integer(i64::from(*b)),
        (Target::Long, Atom::Integer(n)) => Atom::Integer(*n),
        (Target::Long, Atom::Float(x)) => Atom::Integer(round_to_long(*x)),
        (Target::Float, Atom::Boolean(b)) => Atom::Float(f64::from(u8::from(*b))),
        (Target::Float, Atom::Integer(n)) => Atom::Float(long_to_float(*n)),
        (Target::Float, Atom::Float(x)) => Atom::Float(*x),
        _ => return Err(QError::Nyi("cast".into())),
    })
}

/// Half away from zero; `0n` is `0N`, and a float past the long range saturates at `0W` / `-0W`.
pub(super) fn round_to_long(x: f64) -> i64 {
    if x.is_nan() {
        i64::MIN
    } else {
        (x.round() as i64).max(-i64::MAX)
    }
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::Atom(Atom::Character(c)) => Some(c.to_string()),
        Value::Vector(c) => match &**c {
            Column::Char(chars) => Some(chars.iter().collect()),
            _ => None,
        },
        _ => None,
    }
}

/// A string gives a symbol; a (possibly nested) general list of strings recurses and collapses
/// flat symbol items into a symbol vector (`()` gives `` `symbol$() ``).
fn symbol_from_string(v: &Value) -> QResult<Value> {
    if let Some(s) = text(v) {
        return Ok(Value::Atom(Atom::Symbol(Sym::intern(&s))));
    }
    match v {
        Value::List(items) if items.is_empty() => {
            Ok(Value::Vector(Rc::new(Column::Sym(Vec::new()))))
        }
        Value::List(items) => items
            .iter()
            .map(symbol_from_string)
            .collect::<QResult<_>>()
            .map(Value::from_items),
        _ => Err(QError::Type),
    }
}

/// `string x`: an atom gives its text as a char vector (capped at `MAX_ELEMS`), a vector or
/// list a list of the strings of its items (stopping as soon as the logical size passes
/// `MAX_LOGICAL_ITEMS`).
pub fn string(v: &Value) -> QResult<Value> {
    if let Value::Atom(a) = v {
        return atom_string(a, None);
    }
    let mut total = 0u64;
    let out = string_nested(v, &mut total)?;
    out.check_nesting(0)?;
    Ok(out)
}

fn string_nested(v: &Value, total: &mut u64) -> QResult<Value> {
    match v {
        Value::Atom(a) => atom_string(a, Some(total)),
        Value::Vector(c) => {
            add_size(total, 1)?;
            if total.saturating_add(c.len() as u64) > MAX_LOGICAL_ITEMS as u64 {
                return Err(QError::too_many_items(MAX_LOGICAL_ITEMS));
            }
            let mut items = Vec::new();
            for i in 0..c.len() {
                items.push(atom_string(&c.get(i), Some(total))?);
            }
            Ok(Value::List(Rc::new(items)))
        }
        Value::List(list) => {
            add_size(total, 1)?;
            if total.saturating_add(list.len() as u64) > MAX_LOGICAL_ITEMS as u64 {
                return Err(QError::too_many_items(MAX_LOGICAL_ITEMS));
            }
            let mut items = Vec::new();
            for x in list.iter() {
                items.push(string_nested(x, total)?);
            }
            Ok(Value::List(Rc::new(items)))
        }
    }
}

fn add_size(total: &mut u64, n: u64) -> QResult<()> {
    *total = total.saturating_add(n);
    if *total > MAX_LOGICAL_ITEMS as u64 {
        return Err(QError::too_many_items(MAX_LOGICAL_ITEMS));
    }
    Ok(())
}

fn atom_string(a: &Atom, total: Option<&mut u64>) -> QResult<Value> {
    let s = atom_text(a);
    let len = s.chars().count();
    checked_len(index_as_long(len))?;
    if let Some(total) = total {
        add_size(total, (len as u64).max(1))?;
    }
    let mut chars = Vec::with_capacity(len);
    chars.extend(s.chars());
    Ok(Value::Vector(Rc::new(Column::Char(chars))))
}

/// The text of an atom as q's `string` gives it: nulls are empty, floats print in the
/// console's seven digits without the `f` suffix.
fn atom_text(a: &Atom) -> Cow<'static, str> {
    match a {
        Atom::Character(c) => Cow::Owned(c.to_string()),
        Atom::Boolean(b) => Cow::Borrowed(if *b { "1" } else { "0" }),
        Atom::Symbol(s) => Cow::Borrowed(s.as_str()),
        _ if a.is_null() => Cow::Borrowed(""),
        Atom::Float(x) if x.is_infinite() => Cow::Borrowed(if *x < 0.0 { "-0w" } else { "0w" }),
        Atom::Float(x) => Cow::Owned(crate::types::atom::float_digits(*x).0),
        _ => Cow::Owned(a.to_string()),
    }
}
