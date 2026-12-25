//! `` `long$x ``, `` `float$x ``, `` `boolean$x `` and `` `$"str" ``: `$` with a symbol on the
//! left. A cast is atomic over lists. Only booleans, longs and floats convert; every other
//! source or target is `'nyi: cast`, where q casts it.

use super::flat::long_to_float;
use crate::error::{QError, QResult};
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::sym::Sym;
use crate::types::value::{Value, MAX_LOGICAL_ITEMS};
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

/// A string gives a symbol; a list of strings gives a symbol vector.
fn symbol_from_string(v: &Value) -> QResult<Value> {
    if let Some(s) = text(v) {
        return Ok(Value::Atom(Atom::Symbol(Sym::intern(&s))));
    }
    let Value::List(items) = v else {
        return Err(QError::Type);
    };
    let syms = items
        .iter()
        .map(|x| text(x).map(|s| Sym::intern(&s)).ok_or(QError::Type))
        .collect::<QResult<Vec<_>>>()?;
    Ok(Value::Vector(Rc::new(Column::Sym(syms))))
}

/// `string x`: an atom gives its text as a char vector, a vector or list a list of the
/// strings of its items.
pub fn string(v: &Value) -> QResult<Value> {
    match v {
        Value::Atom(a) => Ok(chars(&atom_text(a))),
        Value::Vector(c) => {
            Value::check_len_before_build(c.len(), || false)?;
            // the list's size is the length of its strings, known only as they are built
            let mut total = 1u64;
            let mut items = Vec::new();
            for i in 0..c.len() {
                let text: Vec<char> = atom_text(&c.get(i)).chars().collect();
                total += text.len().max(1) as u64;
                if total > MAX_LOGICAL_ITEMS as u64 {
                    return Err(QError::too_many_items(MAX_LOGICAL_ITEMS));
                }
                items.push(Value::Vector(Rc::new(Column::Char(text))));
            }
            Value::list_checked(items)
        }
        Value::List(items) => {
            Value::list_checked(items.iter().map(string).collect::<QResult<_>>()?)
        }
    }
}

fn chars(s: &str) -> Value {
    Value::Vector(Rc::new(Column::Char(s.chars().collect())))
}

/// The text of an atom as q's `string` gives it: nulls are empty, floats print in the
/// console's seven digits without the `f` suffix.
fn atom_text(a: &Atom) -> String {
    match a {
        Atom::Character(c) => c.to_string(),
        Atom::Boolean(b) => u8::from(*b).to_string(),
        Atom::Symbol(s) => s.as_str().to_string(),
        _ if a.is_null() => String::new(),
        Atom::Float(x) if x.is_infinite() => format!("{}0w", if *x < 0.0 { "-" } else { "" }),
        Atom::Float(x) => crate::types::atom::float_digits(*x).0,
        _ => a.to_string(),
    }
}
