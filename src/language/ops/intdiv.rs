//! `x div y` (floor division) and `x mod y` (remainder `x - y * (x div y)`), atomic like the
//! arithmetic verbs. For a long or boolean dividend with a float divisor, `y` is first rounded to
//! a long as `` `long$y `` does before long floor division (`0N` when the rounded divisor is 0 or
//! null); for a float dividend `div` is `floor(x % y)`. `div` is a float only for a float
//! dividend; `mod` for either operand. A zero divisor or a null operand gives the null of the
//! result type.

use super::atomic;
use super::cast::round_to_long;
use super::flat::{at, collect_to, kind, result_len, Flat, Item, Kind};
use crate::error::{QError, QResult};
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
    atomic(left, right, |l, r| flat(Op::Div, l, r))
}

pub fn modulo(left: &Value, right: &Value) -> QResult<Value> {
    atomic(left, right, |l, r| flat(Op::Mod, l, r))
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
            Op::Div => floor_div(x, y),
            Op::Mod => floor_mod(x, y),
        }
    };
    let Some(n) = result_len(&left, &right)? else {
        return item(0).map(|it| Value::Atom(atom(it)));
    };
    let column = if float_out {
        Column::Float(collect_to(n, |i| Ok(item(i)?.as_float()))?)
    } else {
        Column::Long(collect_to(n, |i| Ok(item(i)?.as_long()))?)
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

/// The floor of `x / y` for non-null operands and `y != 0`; a quotient that is not a long is
/// `'overflow` (q returns a null).
fn floor_quotient(x: f64, y: f64) -> QResult<f64> {
    let q = (x / y).floor();
    if q.abs() >= LONG_RANGE {
        return Err(QError::Overflow);
    }
    Ok(q)
}

fn long_div(a: i64, b: i64) -> i64 {
    let q = a / b;
    let below = a % b != 0 && (a < 0) != (b < 0);
    q - i64::from(below)
}

fn floor_div(x: Item, y: Item) -> QResult<Item> {
    match (x, y) {
        (Item::Long(a), Item::Long(b)) => {
            if a == LONG_NULL || b == LONG_NULL || b == 0 {
                return Ok(Item::Long(LONG_NULL));
            }
            Ok(Item::Long(long_div(a, b)))
        }
        (Item::Long(a), Item::Float(b)) => {
            if a == LONG_NULL || b.is_nan() || b == 0.0 {
                return Ok(Item::Long(LONG_NULL));
            }
            let divisor = round_to_long(b);
            if divisor == 0 {
                // Keep the named `'overflow` deviation for a quotient out of long range.
                floor_quotient(a as f64, b)?;
                return Ok(Item::Long(LONG_NULL));
            }
            Ok(Item::Long(long_div(a, divisor)))
        }
        (Item::Float(a), _) => {
            let b = y.as_float();
            if a.is_nan() || b.is_nan() || b == 0.0 {
                return Ok(Item::Float(f64::NAN));
            }
            floor_quotient(a, b).map(Item::Float)
        }
        _ => unreachable!("only numbers are divided"),
    }
}

fn floor_mod(x: Item, y: Item) -> QResult<Item> {
    if let (Item::Long(a), Item::Long(b)) = (x, y) {
        if a == LONG_NULL || b == LONG_NULL || b == 0 {
            return Ok(Item::Long(LONG_NULL));
        }
        let rem = a % b;
        return Ok(Item::Long(if rem != 0 && (rem < 0) != (b < 0) {
            rem + b
        } else {
            rem
        }));
    }
    let q = floor_div(x, y)?.as_float();
    if q.is_nan() {
        return Ok(Item::Float(f64::NAN));
    }
    Ok(Item::Float(x.as_float() - y.as_float() * q))
}
