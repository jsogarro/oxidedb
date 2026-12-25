use super::BuiltinDef;
use crate::error::{QError, QResult};
use crate::types::atom::float_order;
use crate::types::column::{index_as_long, Column};
use crate::types::sym::Sym;
use crate::types::value::Value;
use std::cmp::Ordering;
use std::rc::Rc;

pub const DEFS: &[BuiltinDef] = &[
    BuiltinDef::new("asc", 1, asc),
    BuiltinDef::new("desc", 1, desc),
    BuiltinDef::new("iasc", 1, iasc),
    BuiltinDef::new("idesc", 1, idesc),
];

fn sym_cmp(a: Sym, b: Sym) -> Ordering {
    if a == b {
        Ordering::Equal
    } else {
        a.as_str().cmp(b.as_str())
    }
}

fn sort_slice<T: Copy>(x: &[T], descending: bool, cmp: impl Fn(&T, &T) -> Ordering) -> Vec<T> {
    let mut out = x.to_vec();
    if descending {
        out.sort_by(|a, b| cmp(b, a));
    } else {
        out.sort_by(cmp);
    }
    out
}

fn sort_column(c: &Column, descending: bool) -> Column {
    match c {
        Column::Bool(x) => Column::Bool(sort_slice(x, descending, bool::cmp)),
        Column::Long(x) => Column::Long(sort_slice(x, descending, i64::cmp)),
        Column::Float(x) => Column::Float(sort_slice(x, descending, |a, b| float_order(*a, *b))),
        Column::Char(x) => Column::Char(sort_slice(x, descending, char::cmp)),
        Column::Sym(x) => Column::Sym(sort_slice(x, descending, |a, b| sym_cmp(*a, *b))),
    }
}

fn sort_pairs<T: Copy>(x: &[T], descending: bool, cmp: impl Fn(&T, &T) -> Ordering) -> Vec<i64> {
    let mut pairs: Vec<(T, i64)> = x
        .iter()
        .enumerate()
        .map(|(i, &k)| (k, index_as_long(i)))
        .collect();
    // every position is distinct, so breaking ties ascending makes the order strict and total;
    // unstable sort produces the same stable result without a scratch allocation
    if descending {
        pairs.sort_unstable_by(|a, b| cmp(&b.0, &a.0).then_with(|| a.1.cmp(&b.1)));
    } else {
        pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
    }
    pairs.into_iter().map(|(_, i)| i).collect()
}

fn column_positions(c: &Column, descending: bool) -> Vec<i64> {
    match c {
        Column::Bool(x) => sort_pairs(x, descending, bool::cmp),
        Column::Long(x) => sort_pairs(x, descending, i64::cmp),
        Column::Float(x) => sort_pairs(x, descending, |a, b| float_order(*a, *b)),
        Column::Char(x) => sort_pairs(x, descending, char::cmp),
        Column::Sym(x) => sort_pairs(x, descending, |a, b| sym_cmp(*a, *b)),
    }
}

/// Whether two items match in type and, for nested general lists, length and item types at every
/// depth.
fn alike(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::List(xs), Value::List(ys)) => {
            Rc::ptr_eq(xs, ys)
                || (xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(x, y)| alike(x, y)))
        }
        _ => a.type_code() == b.type_code(),
    }
}

/// The positions that sort a general list, stable.
fn list_permutation(items: &[Value], descending: bool) -> QResult<Vec<usize>> {
    // q 4.1 sorts or refuses a mixed list inconsistently, so O refuses it outright
    if let Some((first, rest)) = items.split_first() {
        if rest.iter().any(|x| !alike(first, x)) {
            return Err(QError::Nyi("sort of a mixed list".into()));
        }
    }
    let mut idx: Vec<usize> = (0..items.len()).collect();
    if descending {
        idx.sort_by(|&i, &j| items[j].cmp(&items[i]));
    } else {
        idx.sort_by(|&i, &j| items[i].cmp(&items[j]));
    }
    Ok(idx)
}

fn sorted(v: &Value, descending: bool) -> QResult<Value> {
    match v {
        Value::Atom(_) => Err(QError::Rank),
        Value::Vector(c) => Ok(Value::Vector(Rc::new(sort_column(c, descending)))),
        Value::List(items) => {
            let idx = list_permutation(items, descending)?;
            Ok(Value::List(Rc::new(
                idx.iter().map(|&i| items[i].clone()).collect(),
            )))
        }
    }
}

fn asc(args: &[Value]) -> QResult<Value> {
    sorted(&args[0], false)
}

fn desc(args: &[Value]) -> QResult<Value> {
    sorted(&args[0], true)
}

fn iasc(args: &[Value]) -> QResult<Value> {
    positions(&args[0], false)
}

fn idesc(args: &[Value]) -> QResult<Value> {
    positions(&args[0], true)
}

fn positions(v: &Value, descending: bool) -> QResult<Value> {
    let at = match v {
        Value::Atom(_) => return Err(QError::Rank),
        Value::Vector(c) => column_positions(c, descending),
        Value::List(items) => list_permutation(items, descending)?
            .into_iter()
            .map(index_as_long)
            .collect(),
    };
    Ok(Value::Vector(Rc::new(Column::Long(at))))
}
