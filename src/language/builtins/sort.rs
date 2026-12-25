use super::BuiltinDef;
use crate::error::{QError, QResult};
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

/// The positions that sort `v`, stable. Descending reverses the comparison rather than the
/// result, so equal items keep their original order.
fn order(v: &Value, descending: bool) -> QResult<Vec<i64>> {
    let (len, cmp): (usize, Box<dyn Fn(usize, usize) -> Ordering + '_>) = match v {
        Value::Atom(_) => return Err(QError::Rank),
        Value::Vector(c) => (c.len(), Box::new(|i, j| c.get(i).cmp(&c.get(j)))),
        Value::List(items) => {
            // q 4.1 sorts or refuses a mixed list inconsistently, so O refuses it outright
            let kind = items.first().map(Value::type_code);
            if items.iter().any(|x| Some(x.type_code()) != kind) {
                return Err(QError::Nyi("sort of a mixed list".into()));
            }
            (items.len(), Box::new(|i, j| items[i].cmp(&items[j])))
        }
    };
    let mut idx: Vec<usize> = (0..len).collect();
    idx.sort_by(|&i, &j| {
        let o = cmp(i, j);
        if descending {
            o.reverse()
        } else {
            o
        }
    });
    Ok(idx
        .into_iter()
        .map(|i| i64::try_from(i).unwrap_or(i64::MAX))
        .collect())
}

fn permute(v: &Value, idx: &[i64]) -> Value {
    match v {
        Value::Vector(c) => Value::Vector(Rc::new(c.index(idx))),
        Value::List(items) => Value::List(Rc::new(
            idx.iter().map(|&i| items[i as usize].clone()).collect(),
        )),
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
    Ok(Value::Vector(Rc::new(Column::Long(order(v, descending)?))))
}
