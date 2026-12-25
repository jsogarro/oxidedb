use super::BuiltinDef;
use crate::error::{QError, QResult};
use crate::language::ast::Verb;
use crate::language::ops::{self, long_to_float, Flat};
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;

pub const DEFS: &[BuiltinDef] = &[
    BuiltinDef {
        name: "sum",
        arity: 1,
        call: sum,
    },
    BuiltinDef {
        name: "prd",
        arity: 1,
        call: prd,
    },
    BuiltinDef {
        name: "min",
        arity: 1,
        call: min,
    },
    BuiltinDef {
        name: "max",
        arity: 1,
        call: max,
    },
    BuiltinDef {
        name: "avg",
        arity: 1,
        call: avg,
    },
];

fn long(n: i64) -> Value {
    Value::Atom(Atom::Integer(n))
}

/// Fold the items of a general list with `f`, starting from the first item; `()` gives `()`,
/// as in q.
fn fold_items(items: &[Value], f: impl Fn(&Value, &Value) -> QResult<Value>) -> QResult<Value> {
    match items.split_first() {
        None => Ok(Value::from_items(Vec::new())),
        Some((first, rest)) => rest.iter().try_fold(first.clone(), |acc, x| f(&acc, x)),
    }
}

/// `sum`/`prd` of a vector: nulls are skipped, booleans count as longs, `id` is the result for
/// nothing. Overflow is an error, as for `+` and `*`.
fn column_fold(
    c: &Column,
    long_op: fn(i64, i64) -> Option<i64>,
    float_op: fn(f64, f64) -> f64,
    id: i64,
) -> QResult<Value> {
    let folded = match c {
        Column::Bool(v) => v.iter().map(|&b| i64::from(b)).try_fold(id, long_op),
        Column::Long(v) => v
            .iter()
            .copied()
            .filter(|&n| n != i64::MIN)
            .try_fold(id, long_op)
            .filter(|&n| n != i64::MIN),
        Column::Float(v) => {
            let x = v.iter().copied().filter(|x| !x.is_nan());
            return Ok(Value::Atom(Atom::Float(x.fold(id as f64, float_op))));
        }
        Column::Char(_) | Column::Sym(_) => return Err(QError::Type),
    };
    folded.map(long).ok_or(QError::Overflow)
}

/// An atom goes through the verb with its identity, so booleans become longs and characters
/// and symbols are `'type`.
fn reduce(v: &Value, verb: Verb, id: i64) -> QResult<Value> {
    match v {
        Value::Atom(_) => ops::dyad(verb, v, &long(id)),
        Value::Vector(c) if verb == Verb::Add => column_fold(c, i64::checked_add, |a, b| a + b, id),
        Value::Vector(c) => column_fold(c, i64::checked_mul, |a, b| a * b, id),
        Value::List(items) => fold_items(items, |a, b| ops::dyad(verb, a, b)),
    }
}

fn sum(args: &[Value]) -> QResult<Value> {
    reduce(&args[0], Verb::Add, 0)
}

fn prd(args: &[Value]) -> QResult<Value> {
    reduce(&args[0], Verb::Multiply, 1)
}

fn max(args: &[Value]) -> QResult<Value> {
    extreme(&args[0], true)
}

fn min(args: &[Value]) -> QResult<Value> {
    extreme(&args[0], false)
}

/// Nulls are ignored; nothing at all gives the identity (`-0W` for `max`, `0W` for `min`).
fn extreme(v: &Value, max: bool) -> QResult<Value> {
    match v {
        Value::Atom(_) => Ok(v.clone()),
        Value::Vector(c) => column_extreme(c, max).map(Value::Atom),
        // `Greater` stands for max and `Less` for min
        Value::List(items) => {
            let verb = if max { Verb::Greater } else { Verb::Less };
            fold_items(items, |a, b| ops::atomic(verb, a, b, pick))
        }
    }
}

fn column_extreme(c: &Column, max: bool) -> QResult<Atom> {
    Ok(match c {
        Column::Bool(v) => Atom::Boolean(if max {
            v.iter().any(|&b| b)
        } else {
            v.iter().all(|&b| b)
        }),
        Column::Long(v) => {
            let live = v.iter().copied().filter(|&n| n != i64::MIN);
            Atom::Integer(if max { live.max() } else { live.min() }.unwrap_or(if max {
                -i64::MAX
            } else {
                i64::MAX
            }))
        }
        Column::Float(v) => {
            let live = v.iter().copied().filter(|x| !x.is_nan());
            Atom::Float(if max {
                live.fold(f64::NEG_INFINITY, f64::max)
            } else {
                live.fold(f64::INFINITY, f64::min)
            })
        }
        // q's own answers for an empty character vector
        Column::Char(v) => Atom::Character(
            if max { v.iter().max() } else { v.iter().min() }
                .copied()
                .unwrap_or(if max { '\0' } else { '\u{ff}' }),
        ),
        Column::Sym(_) => return Err(QError::Type),
    })
}

/// The larger (`Greater`) or smaller (`Less`) of two operands, position by position; a null
/// loses to any value. The leaf of the item-wise `max`/`min` over a general list.
fn pick(verb: Verb, left: Flat, right: Flat) -> QResult<Value> {
    let max = verb == Verb::Greater;
    let elements = |f: Flat| match f {
        Flat::Atom(a) => (vec![a.clone()], true),
        Flat::Col(c) => ((0..c.len()).map(|i| c.get(i)).collect::<Vec<_>>(), false),
    };
    let (xs, x_atom) = elements(left);
    let (ys, y_atom) = elements(right);
    let n = match (x_atom, y_atom) {
        (true, _) => ys.len(),
        (false, true) => xs.len(),
        (false, false) if xs.len() == ys.len() => xs.len(),
        (false, false) => return Err(QError::Length),
    };
    let at = |v: &[Atom], atom: bool, i: usize| v[if atom { 0 } else { i }].clone();
    let out = (0..n)
        .map(|i| pick_atom(max, &at(&xs, x_atom, i), &at(&ys, y_atom, i)))
        .collect::<QResult<Vec<_>>>()?;
    if x_atom && y_atom {
        return Ok(Value::Atom(out[0].clone()));
    }
    Ok(Value::from_items(
        out.into_iter().map(Value::Atom).collect(),
    ))
}

fn pick_atom(max: bool, a: &Atom, b: &Atom) -> QResult<Atom> {
    let int = |x: &Atom| match x {
        Atom::Boolean(b) => Some(i64::from(*b)),
        Atom::Integer(n) => Some(*n),
        _ => None,
    };
    let float = |x: &Atom| match x {
        Atom::Float(f) => Some(*f),
        _ => int(x).map(long_to_float),
    };
    if let (Some(x), Some(y)) = (int(a), int(b)) {
        // the long null is the lowest long, so only `min` has to step over it
        let live = if max {
            x.max(y)
        } else if x == i64::MIN {
            y
        } else if y == i64::MIN {
            x
        } else {
            x.min(y)
        };
        return Ok(Atom::Integer(live));
    }
    match (a, b, float(a), float(b)) {
        (_, _, Some(x), Some(y)) => Ok(Atom::Float(if max { x.max(y) } else { x.min(y) })),
        (Atom::Character(x), Atom::Character(y), ..) => {
            Ok(Atom::Character(*if max { x.max(y) } else { x.min(y) }))
        }
        _ => Err(QError::Type),
    }
}

fn avg(args: &[Value]) -> QResult<Value> {
    match &args[0] {
        v @ Value::Atom(_) => ops::dyad(Verb::Divide, v, &long(1)),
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
