use super::BuiltinDef;
use crate::error::{QError, QResult};
use crate::language::ast::Verb;
use crate::language::ops::{self, at, result_len, Flat, Item};
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;

pub const DEFS: &[BuiltinDef] = &[
    BuiltinDef::new("sum", 1, sum),
    BuiltinDef::new("prd", 1, prd),
    BuiltinDef::new("min", 1, min),
    BuiltinDef::new("max", 1, max),
    BuiltinDef::new("avg", 1, avg),
];

fn long_value(n: i64) -> Value {
    Value::Atom(Atom::Integer(n))
}

/// Fold the items of a general list with `f`; `()` gives `()`, as in q.
fn fold_items(items: &[Value], f: impl Fn(&Value, &Value) -> QResult<Value>) -> QResult<Value> {
    match items.split_first() {
        None => Ok(Value::from_items(Vec::new())),
        Some((first, rest)) => rest.iter().try_fold(first.clone(), |acc, x| f(&acc, x)),
    }
}

/// How `sum` and `prd` fold: the verb for items and atoms, the checked long and plain float
/// operations for vectors, and the result for nothing.
struct Fold {
    verb: Verb,
    long_op: fn(i64, i64) -> Option<i64>,
    float_op: fn(f64, f64) -> f64,
    id: i64,
}

const SUM: Fold = Fold {
    verb: Verb::Add,
    long_op: i64::checked_add,
    float_op: |a, b| a + b,
    id: 0,
};

const PRD: Fold = Fold {
    verb: Verb::Multiply,
    long_op: i64::checked_mul,
    float_op: |a, b| a * b,
    id: 1,
};

/// Nulls are skipped and booleans count as longs. Overflow is an error, as for `+` and `*`.
fn column_fold(c: &Column, fold: &Fold) -> QResult<Value> {
    let Fold {
        long_op,
        float_op,
        id,
        ..
    } = *fold;
    let folded = match c {
        Column::Bool(v) => v.iter().map(|&b| i64::from(b)).try_fold(id, long_op),
        Column::Long(v) => v
            .iter()
            .copied()
            .filter(|&n| n != i64::MIN)
            .try_fold(id, long_op)
            // a total that lands on the null sentinel is overflow, not a null
            .filter(|&n| n != i64::MIN),
        Column::Float(v) => {
            let x = v.iter().copied().filter(|x| !x.is_nan());
            return Ok(Value::Atom(Atom::Float(x.fold(id as f64, float_op))));
        }
        Column::Char(_) | Column::Sym(_) => return Err(QError::Type),
    };
    folded.map(long_value).ok_or(QError::Overflow)
}

/// An atom goes through the verb with its identity, so booleans become longs and characters
/// and symbols are `'type`.
fn reduce(v: &Value, fold: &Fold) -> QResult<Value> {
    match v {
        Value::Atom(_) => ops::dyad(fold.verb, v, &long_value(fold.id)),
        Value::Vector(c) => column_fold(c, fold),
        Value::List(items) => fold_items(items, |a, b| ops::dyad(fold.verb, a, b)),
    }
}

fn sum(args: &[Value]) -> QResult<Value> {
    reduce(&args[0], &SUM)
}

fn prd(args: &[Value]) -> QResult<Value> {
    reduce(&args[0], &PRD)
}

fn max(args: &[Value]) -> QResult<Value> {
    extreme(&args[0], Extreme::Max)
}

fn min(args: &[Value]) -> QResult<Value> {
    extreme(&args[0], Extreme::Min)
}

#[derive(Clone, Copy)]
enum Extreme {
    Max,
    Min,
}

impl Extreme {
    /// The long null is the lowest long, so only `Min` has to step over it.
    fn of_two_longs(self, x: i64, y: i64) -> i64 {
        match self {
            Extreme::Max => x.max(y),
            Extreme::Min if x == i64::MIN => y,
            Extreme::Min if y == i64::MIN => x,
            Extreme::Min => x.min(y),
        }
    }

    /// `f64::max` and `f64::min` return the other operand for a NaN.
    fn of_two_floats(self, x: f64, y: f64) -> f64 {
        match self {
            Extreme::Max => x.max(y),
            Extreme::Min => x.min(y),
        }
    }

    fn of_two_chars(self, x: char, y: char) -> char {
        match self {
            Extreme::Max => x.max(y),
            Extreme::Min => x.min(y),
        }
    }

    fn of_bools(self, v: &[bool]) -> bool {
        match self {
            Extreme::Max => v.iter().any(|&b| b),
            Extreme::Min => v.iter().all(|&b| b),
        }
    }

    /// `-0W` for `max` and `0W` for `min` when there is nothing live.
    fn of_longs(self, live: impl Iterator<Item = i64>) -> i64 {
        match self {
            Extreme::Max => live.max().unwrap_or(-i64::MAX),
            Extreme::Min => live.min().unwrap_or(i64::MAX),
        }
    }

    fn of_floats(self, live: impl Iterator<Item = f64>) -> f64 {
        match self {
            Extreme::Max => live.fold(f64::NEG_INFINITY, f64::max),
            Extreme::Min => live.fold(f64::INFINITY, f64::min),
        }
    }

    /// q's own answers for an empty character vector.
    fn of_chars(self, v: &[char]) -> char {
        match self {
            Extreme::Max => v.iter().max().copied().unwrap_or('\0'),
            Extreme::Min => v.iter().min().copied().unwrap_or('\u{ff}'),
        }
    }
}

/// Nulls are ignored; nothing at all gives the identity (`-0W` for `max`, `0W` for `min`).
fn extreme(v: &Value, e: Extreme) -> QResult<Value> {
    match v {
        Value::Atom(_) => Ok(v.clone()),
        Value::Vector(c) => column_extreme(c, e).map(Value::Atom),
        Value::List(items) => fold_items(items, |a, b| ops::atomic(a, b, |l, r| pick(e, l, r))),
    }
}

fn column_extreme(c: &Column, e: Extreme) -> QResult<Atom> {
    Ok(match c {
        Column::Bool(v) => Atom::Boolean(e.of_bools(v)),
        Column::Long(v) => Atom::Integer(e.of_longs(v.iter().copied().filter(|&n| n != i64::MIN))),
        Column::Float(v) => Atom::Float(e.of_floats(v.iter().copied().filter(|x| !x.is_nan()))),
        Column::Char(v) => Atom::Character(e.of_chars(v)),
        Column::Sym(_) => return Err(QError::Type),
    })
}

/// The larger or smaller of two operands, position by position; a null loses to any value.
/// The leaf of the item-wise `max`/`min` over a general list.
fn pick(e: Extreme, left: Flat, right: Flat) -> QResult<Value> {
    let booleans = is_boolean(&left) && is_boolean(&right);
    let one = |i| {
        let picked = pick_atom(e, at(&left, i)?, at(&right, i)?)?;
        Ok(Value::Atom(match picked {
            Atom::Integer(n) if booleans => Atom::Boolean(n != 0),
            other => other,
        }))
    };
    match result_len(&left, &right)? {
        None => one(0),
        Some(n) => (0..n)
            .map(one)
            .collect::<QResult<_>>()
            .map(Value::from_items),
    }
}

/// Booleans are read as longs, so a pair of them is turned back into a boolean afterwards.
fn is_boolean(f: &Flat) -> bool {
    matches!(f, Flat::Atom(Atom::Boolean(_)) | Flat::Col(Column::Bool(_)))
}

fn pick_atom(e: Extreme, left: Item, right: Item) -> QResult<Atom> {
    match (left, right) {
        (Item::Long(x), Item::Long(y)) => Ok(Atom::Integer(e.of_two_longs(x, y))),
        (Item::Char(x), Item::Char(y)) => Ok(Atom::Character(e.of_two_chars(x, y))),
        (Item::Sym(_) | Item::Char(_), _) | (_, Item::Sym(_) | Item::Char(_)) => Err(QError::Type),
        _ => Ok(Atom::Float(
            e.of_two_floats(left.as_float(), right.as_float()),
        )),
    }
}

fn avg(args: &[Value]) -> QResult<Value> {
    match &args[0] {
        v @ Value::Atom(_) => ops::dyad(Verb::Divide, v, &long_value(1)),
        Value::Vector(c) => column_avg(c),
        Value::List(items) if items.is_empty() => Ok(Value::Atom(Atom::Float(f64::NAN))),
        Value::List(items) => {
            let total = fold_items(items, |a, b| ops::dyad(Verb::Add, a, b))?;
            ops::dyad(
                Verb::Divide,
                &total,
                &Value::Atom(Atom::Float(items.len() as f64)),
            )
        }
    }
}

/// Mean of the non-null items; none gives `0n` (0/0). Longs are summed as floats, so a total
/// beyond 2^53 loses precision instead of wrapping.
fn column_avg(c: &Column) -> QResult<Value> {
    let (total, n) = match c {
        Column::Bool(v) => (v.iter().filter(|&&b| b).count() as f64, v.len()),
        Column::Long(v) => v
            .iter()
            .filter(|&&x| x != i64::MIN)
            .fold((0.0, 0), |(s, n), &x| (s + x as f64, n + 1)),
        Column::Float(v) => v
            .iter()
            .filter(|x| !x.is_nan())
            .fold((0.0, 0), |(s, n), &x| (s + x, n + 1)),
        Column::Char(_) | Column::Sym(_) => return Err(QError::Type),
    };
    Ok(Value::Atom(Atom::Float(total / n as f64)))
}
