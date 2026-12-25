use super::BuiltinDef;
use crate::error::{QError, QResult};
use crate::types::atom::{float_order, Atom};
use crate::types::column::Column;
use crate::types::value::Value;
use std::cmp::Ordering;
use std::rc::Rc;

pub const DEFS: &[BuiltinDef] = &[
    BuiltinDef {
        name: "asc",
        arity: 1,
        call: asc,
    },
    BuiltinDef {
        name: "desc",
        arity: 1,
        call: desc,
    },
    BuiltinDef {
        name: "iasc",
        arity: 1,
        call: iasc,
    },
    BuiltinDef {
        name: "idesc",
        arity: 1,
        call: idesc,
    },
];

/// Sorts the positions `idx` by `x`, stable. Descending reverses the comparison rather than the
/// result, so equal items keep their original order.
fn sort_by<T>(idx: &mut [usize], x: &[T], descending: bool, cmp: impl Fn(&T, &T) -> Ordering) {
    if descending {
        idx.sort_by(|&i, &j| cmp(&x[j], &x[i]));
    } else {
        idx.sort_by(|&i, &j| cmp(&x[i], &x[j]));
    }
}

/// The positions that sort `v`, stable.
fn order(v: &Value, descending: bool) -> QResult<Vec<usize>> {
    match v {
        Value::Atom(_) => Err(QError::Rank),
        Value::Vector(c) => {
            let mut idx: Vec<usize> = (0..c.len()).collect();
            match &**c {
                Column::Bool(x) => sort_by(&mut idx, x, descending, bool::cmp),
                Column::Long(x) => sort_by(&mut idx, x, descending, i64::cmp),
                Column::Float(x) => sort_by(&mut idx, x, descending, |a, b| float_order(*a, *b)),
                Column::Char(x) => sort_by(&mut idx, x, descending, char::cmp),
                Column::Sym(x) => sort_by(&mut idx, x, descending, |a, b| {
                    Atom::Symbol(*a).cmp(&Atom::Symbol(*b))
                }),
            }
            Ok(idx)
        }
        Value::List(items) => {
            // q 4.1 sorts or refuses a mixed list inconsistently, so O refuses it outright
            let kind = items.first().map(Value::type_code);
            if items.iter().any(|x| Some(x.type_code()) != kind) {
                return Err(QError::Nyi("sort of a mixed list".into()));
            }
            let mut idx: Vec<usize> = (0..items.len()).collect();
            sort_by(&mut idx, items, descending, Value::cmp);
            Ok(idx)
        }
    }
}

fn permute(v: &Value, idx: &[usize]) -> Value {
    match v {
        Value::Vector(c) => Value::Vector(Rc::new(c.permute(idx))),
        Value::List(items) => Value::List(Rc::new(idx.iter().map(|&i| items[i].clone()).collect())),
        Value::Atom(_) => v.clone(),
    }
}

fn sorted(v: &Value, descending: bool) -> QResult<Value> {
    Ok(permute(v, &order(v, descending)?))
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
    let at = order(v, descending)?;
    // positions are below `MAX_ELEMS`, so the conversion cannot saturate
    let at = at.into_iter().map(|i| i64::try_from(i).unwrap_or(i64::MAX));
    Ok(Value::Vector(Rc::new(Column::Long(at.collect()))))
}
