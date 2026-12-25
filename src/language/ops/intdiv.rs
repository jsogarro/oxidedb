//! `x div y` (floor division) and `x mod y` (floor modulus, the sign of the divisor), atomic like
//! the arithmetic verbs. `div` is a float only for a float dividend; `mod` for either operand.
//! A zero divisor or a null operand gives the null of the result type.

use super::compare::{at, count, kind, Item, Kind};
use super::{atomic, long_to_float, Flat};
use crate::error::{QError, QResult};
use crate::language::ast::Verb;
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;
use std::rc::Rc;

/// 2^63: a quotient at or beyond it is not a long.
const LONG_RANGE: f64 = 9_223_372_036_854_775_808.0;
const LONG_NULL: i64 = i64::MIN;

#[derive(Clone, Copy)]
enum Op {
    Div,
    Mod,
}

pub fn div(left: &Value, right: &Value) -> QResult<Value> {
    // `atomic` forwards a verb that neither leaf reads
    atomic(Verb::Divide, left, right, |_, l, r| flat(Op::Div, l, r))
}

pub fn modulo(left: &Value, right: &Value) -> QResult<Value> {
    atomic(Verb::Divide, left, right, |_, l, r| flat(Op::Mod, l, r))
}

fn is_float(f: &Flat) -> bool {
    matches!(f, Flat::Atom(Atom::Float(_)) | Flat::Col(Column::Float(_)))
}

fn flat(op: Op, left: Flat, right: Flat) -> QResult<Value> {
    if kind(&left)? != Kind::Number || kind(&right)? != Kind::Number {
        return Err(QError::Type);
    }
    let float_out = match op {
        Op::Div => is_float(&left),
        Op::Mod => is_float(&left) || is_float(&right),
    };
    let item = |i| -> QResult<Item> {
        let (x, y) = (at(&left, i)?, at(&right, i)?);
        match op {
            Op::Div => floor_div(x, y, float_out),
            Op::Mod => floor_mod(x, y, float_out),
        }
    };
    let Some(n) = count(&left, &right)? else {
        return item(0).map(|it| Value::Atom(atom(it)));
    };
    let items = (0..n).map(item).collect::<QResult<Vec<_>>>()?;
    let column = if float_out {
        Column::Float(items.into_iter().map(float).collect())
    } else {
        Column::Long(items.into_iter().map(long).collect())
    };
    Ok(Value::Vector(Rc::new(column)))
}

fn atom(it: Item) -> Atom {
    match it {
        Item::Long(n) => Atom::Integer(n),
        Item::Float(x) => Atom::Float(x),
        _ => unreachable!("only numbers are divided"),
    }
}

fn long(it: Item) -> i64 {
    match it {
        Item::Long(n) => n,
        _ => unreachable!("a long result holds only longs"),
    }
}

fn float(it: Item) -> f64 {
    match it {
        Item::Float(x) => x,
        _ => unreachable!("a float result holds only floats"),
    }
}

fn null(float_out: bool) -> Item {
    if float_out {
        Item::Float(f64::NAN)
    } else {
        Item::Long(LONG_NULL)
    }
}

fn as_float(it: Item) -> f64 {
    match it {
        Item::Long(n) => long_to_float(n),
        Item::Float(x) => x,
        _ => unreachable!("only numbers are divided"),
    }
}

/// The floor of `x / y` for non-null operands and `y != 0`; a quotient that is not a long is
/// `'overflow` (q returns a null).
fn floor_quotient(x: f64, y: f64) -> QResult<f64> {
    let q = (x / y).floor();
    if q.abs() >= LONG_RANGE {
        return Err(QError::Overflow);
    }
    Ok(q)
}

fn undefined(x: Item, y: Item) -> bool {
    if let (Item::Long(a), Item::Long(b)) = (x, y) {
        return a == LONG_NULL || b == LONG_NULL || b == 0;
    }
    let (a, b) = (as_float(x), as_float(y));
    a.is_nan() || b.is_nan() || b == 0.0
}

fn floor_div(x: Item, y: Item, float_out: bool) -> QResult<Item> {
    if undefined(x, y) {
        return Ok(null(float_out));
    }
    if let (Item::Long(a), Item::Long(b)) = (x, y) {
        let q = a / b;
        let below = a % b != 0 && (a < 0) != (b < 0);
        return Ok(Item::Long(q - i64::from(below)));
    }
    let q = floor_quotient(as_float(x), as_float(y))?;
    Ok(if float_out {
        Item::Float(q)
    } else {
        Item::Long(q as i64)
    })
}

fn floor_mod(x: Item, y: Item, float_out: bool) -> QResult<Item> {
    if undefined(x, y) {
        return Ok(null(float_out));
    }
    if let (Item::Long(a), Item::Long(b)) = (x, y) {
        let rem = a % b;
        return Ok(Item::Long(if rem != 0 && (rem < 0) != (b < 0) {
            rem + b
        } else {
            rem
        }));
    }
    let divisor = as_float(y);
    floor_quotient(as_float(x), divisor)?;
    let rem = as_float(x) % divisor;
    let shift = rem != 0.0 && (rem < 0.0) != (divisor < 0.0);
    // nothing of a finite dividend fits below an infinite divisor on its own side
    if divisor.is_infinite() && !shift {
        return Ok(Item::Float(f64::NAN));
    }
    Ok(Item::Float(if shift { rem + divisor } else { rem }))
}
