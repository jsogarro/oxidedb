//! `x_y`: an atom `x` (long or boolean) drops that many items from the front of list `y` (from
//! the back when negative); a list `x` with an atom `y` removes the item at long index `y`; a
//! long vector `x` with a list `y` cuts `y` at those indexes.

use super::take::count;
use crate::error::{QError, QResult};
use crate::types::atom::Atom;
use crate::types::column::Column;
use crate::types::value::Value;

pub fn dyad(left: &Value, right: &Value) -> QResult<Value> {
    match (left, right) {
        (Value::Atom(_), _) => drop_count(count(left)?, right),
        (_, Value::Atom(index)) => remove_item(left, index),
        _ => cut(left, right),
    }
}

fn len(v: &Value) -> QResult<usize> {
    if matches!(v, Value::Atom(_)) {
        return Err(QError::Type);
    }
    Ok(v.item_count())
}

/// The items `from..to` of a list; a general list renormalises, as every list built from items.
fn slice(v: &Value, from: usize, to: usize) -> Value {
    match v {
        Value::Vector(c) => Value::vector(c.slice(from, to)),
        Value::List(l) => Value::from_items(l[from..to].to_vec()),
        Value::Atom(_) => unreachable!("slice of a list"),
    }
}

fn drop_count(n: i64, list: &Value) -> QResult<Value> {
    let len = len(list)?;
    let dropped = usize::try_from(n.unsigned_abs()).map_or(len, |d| d.min(len));
    Ok(if n < 0 {
        slice(list, 0, len - dropped)
    } else {
        slice(list, dropped, len)
    })
}

/// An index outside the list, or the long null, removes nothing.
fn remove_item(list: &Value, index: &Atom) -> QResult<Value> {
    let Atom::Integer(i) = index else {
        return Err(QError::Type);
    };
    let len = len(list)?;
    let Some(at) = usize::try_from(*i).ok().filter(|&at| at < len) else {
        return Ok(list.clone());
    };
    Ok(match list {
        Value::Vector(c) => {
            let mut mask = vec![true; len];
            mask[at] = false;
            Value::vector(c.filter_mask(&mask, true))
        }
        Value::List(l) => {
            let kept = l.iter().enumerate().filter(|&(p, _)| p != at);
            Value::from_items(kept.map(|(_, item)| item.clone()).collect())
        }
        Value::Atom(_) => unreachable!("len rejected the atom"),
    })
}

fn cut(indexes: &Value, list: &Value) -> QResult<Value> {
    let Value::Vector(c) = indexes else {
        return Err(QError::Type);
    };
    let Column::Long(at) = &**c else {
        return Err(QError::Type);
    };
    let len = len(list)?;
    let ascending = at.windows(2).all(|w| w[0] <= w[1]);
    let in_range = at
        .iter()
        .all(|&i| usize::try_from(i).is_ok_and(|i| i <= len));
    if !ascending || !in_range {
        return Err(QError::Domain);
    }
    // every piece is a vector or a list, so the result is a list of `at.len()` items
    Value::check_len_before_build(at.len(), || false)?;
    let ends = at.iter().skip(1).map(|&i| i as usize).chain([len]);
    let pieces = at
        .iter()
        .zip(ends)
        .map(|(&from, to)| slice(list, from as usize, to));
    Ok(Value::from_items(pieces.collect()))
}
