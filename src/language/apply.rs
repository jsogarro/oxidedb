//! Applying a value to arguments: `v i`, `v[i]`. A vector or general list is
//! indexed; an atom cannot be applied (q treats an integer atom applied to an
//! argument as a file handle, which O does not imitate).

use crate::error::{QError, QResult};
use crate::types::atom::Atom;
use crate::types::column::{checked_len, index_as_long, Column};
use crate::types::value::Value;
use crate::types::value::{Sizer, MAX_LOGICAL_ITEMS, MAX_VALUE_DEPTH};
use std::borrow::Cow;
use std::rc::Rc;

/// `f[args]`. No arguments gives `f` back; a vector takes one index. A general list result is
/// checked against the nesting and size caps: repeated positions share one item many times, and
/// a nested index adds its depth to the result's.
pub fn apply(f: &Value, args: &[Value]) -> QResult<Value> {
    let mut target = Cow::Borrowed(f);
    let mut rest = args;
    // Leading atom indexes drill one item at a time without building a list, so `l[0;j]`
    // reaches the same single-index path (and vector cap) as `l[0][j]`.
    while let [i @ Value::Atom(_), tail @ ..] = rest {
        if tail.is_empty() {
            break;
        }
        if !matches!(*target, Value::List(_)) {
            return Err(QError::Type);
        }
        target = Cow::Owned(index(&target, i)?);
        rest = tail;
    }
    match (&*target, rest) {
        (Value::Atom(_), _) => Err(QError::Type),
        (_, []) => Ok(target.into_owned()),
        (_, [i]) => {
            let out = index(&target, i)?;
            // An atom index returns an existing item (or its null shape), already within the caps.
            if !matches!(i, Value::Atom(_)) && matches!(out, Value::List(_)) {
                out.check_nesting(0)?;
            }
            Ok(out)
        }
        // q gives `'type`, not `'rank`, for an index past the depth of the data
        (Value::Vector(_), _) => Err(QError::Type),
        (Value::List(_), _) => {
            // Each index spreads the result; check the running product at each position and stop
            // at an empty index so a trailing empty index cannot hide the cells built before it,
            // while a leading empty index builds nothing.
            let width = |i: &Value| match i {
                Value::Atom(_) => 1,
                Value::Vector(c) => c.len() as u64,
                Value::List(l) if l.is_empty() => 0,
                Value::List(_) => i.logical_size(),
            };
            let mut cells = 1u64;
            for i in rest {
                let w = width(i);
                if w == 0 {
                    break;
                }
                cells = cells.saturating_mul(w);
                if cells > MAX_LOGICAL_ITEMS as u64 {
                    return Err(QError::too_many_items(MAX_LOGICAL_ITEMS));
                }
            }
            let out = at_depth(&target, rest)?;
            if matches!(out, Value::List(_)) {
                out.check_nesting(0)?;
            }
            Ok(out)
        }
    }
}

/// `f[i;j;...]`: `i` selects items of `f`, and the rest indexes each selected item in turn.
fn at_depth(f: &Value, idx: &[Value]) -> QResult<Value> {
    let [i, rest @ ..] = idx else {
        return Ok(f.clone());
    };
    match f {
        Value::Atom(_) => Err(QError::Type),
        _ if rest.is_empty() => index(f, i),
        Value::Vector(_) => Err(QError::Type),
        Value::List(_) => {
            // q rejects a non-empty general list at any depth-index position except the last
            if matches!(i, Value::List(l) if !l.is_empty()) {
                return Err(QError::Type);
            }
            match (index(f, i)?, i) {
                (item, Value::Atom(_)) => at_depth(&item, rest),
                (Value::List(items), _) => items
                    .iter()
                    .map(|x| at_depth(x, rest))
                    .collect::<QResult<_>>()
                    .map(Value::from_items),
                // `i` picked atoms or a vector of them, which a further index cannot enter
                _ => Err(QError::Type),
            }
        }
    }
}

/// An index atom as a position; negative and out-of-range positions are
/// handled by the caller (they give nulls). Booleans count as 0 and 1, as in q.
fn position(a: &Atom) -> QResult<i64> {
    match a {
        Atom::Integer(n) => Ok(*n),
        Atom::Boolean(b) => Ok(i64::from(*b)),
        _ => Err(QError::Type),
    }
}

fn index(f: &Value, i: &Value) -> QResult<Value> {
    index_with_null(f, i, &mut None)
}

/// Indexes `target` by `idx`, building the out-of-range null of a general list at most once per
/// call so repeated out-of-range positions share one `Rc` instead of copying per position.
fn index_with_null(target: &Value, idx: &Value, null: &mut Option<Value>) -> QResult<Value> {
    match idx {
        Value::Atom(atom) => {
            let pos = usize::try_from(position(atom)?).unwrap_or(usize::MAX);
            Ok(match target {
                Value::Vector(col) => Value::Atom(col.get(pos)),
                Value::List(items) => items
                    .get(pos)
                    .cloned()
                    .unwrap_or_else(|| null.get_or_insert_with(|| null_like(items)).clone()),
                Value::Atom(_) => unreachable!("atoms are rejected before indexing"),
            })
        }
        Value::Vector(col) => {
            let positions: Cow<[i64]> = match &**col {
                Column::Long(vals) => Cow::Borrowed(vals),
                Column::Bool(vals) => Cow::Owned(vals.iter().map(|&b| i64::from(b)).collect()),
                _ => return Err(QError::Type),
            };
            Ok(match target {
                Value::Vector(col) => Value::Vector(Rc::new(col.index(&positions))),
                Value::List(items) => {
                    // an out-of-range position gives the first item's null, an atom of its type
                    let pick = |&pos: &i64| {
                        usize::try_from(pos)
                            .ok()
                            .and_then(|pos| items.get(pos))
                            .or(items.first())
                    };
                    Value::check_len_before_build(positions.len(), || {
                        positions
                            .iter()
                            .all(|pos| matches!(pick(pos), Some(Value::Atom(_))))
                            && Value::items_are_simple(positions.iter().filter_map(pick))
                    })?;
                    let out = positions
                        .iter()
                        .map(|&pos| {
                            usize::try_from(pos)
                                .ok()
                                .and_then(|pos| items.get(pos))
                                .cloned()
                                .unwrap_or_else(|| {
                                    null.get_or_insert_with(|| null_like(items)).clone()
                                })
                        })
                        .collect();
                    Value::from_items(out)
                }
                Value::Atom(_) => unreachable!("atoms are rejected before indexing"),
            })
        }
        Value::List(items) => {
            let out = items.iter().map(|item| index_with_null(target, item, null));
            Ok(Value::from_items(out.collect::<QResult<_>>()?))
        }
    }
}

/// What an out-of-range index into a general list gives: the null of its first item
/// (an atom's null, an empty vector of a vector's type, a list of nulls for a list),
/// and `()` for the empty list.
fn null_like(items: &[Value]) -> Value {
    items
        .first()
        .map_or_else(|| Value::List(Rc::default()), null_of)
}

fn null_of(v: &Value) -> Value {
    match v {
        Value::Atom(a) => Value::Atom(a.null_like()),
        Value::Vector(c) => Value::Vector(Rc::new(c.index(&[]))),
        Value::List(inner) => Value::from_items(inner.iter().map(null_of).collect()),
    }
}

/// `target[idx]:val`, in place (copy-on-write when the vector is shared). Checked in q's order,
/// and nothing changes on an error: the index must be long or boolean atoms (`'type`), every
/// position in range (`'length`, where a read gives a null), the value's count must fit
/// (`'length`), and for a vector its type must match exactly (`'type`: no promotion); for a
/// general list the new items must not nest past `MAX_VALUE_DEPTH` (`'limit`). An atom cannot
/// be amended. A general list takes any value; one that ends up with all items of one atom
/// type collapses to a vector, as in q.
pub fn amend(target: &mut Value, idx: &Value, val: &Value) -> QResult<()> {
    let len = match target {
        Value::Atom(_) => return Err(QError::Type),
        Value::Vector(c) => c.len(),
        Value::List(items) => items.len(),
    };
    // an empty general list is an empty index: nothing changes, whatever the value
    if matches!(idx, Value::List(items) if items.is_empty()) {
        return Ok(());
    }
    let (pos, scalar) = index_positions(idx, len)?;
    match target {
        Value::Vector(col) => {
            let src = vector_source(val, scalar, pos.len())?;
            // before make_mut, so a failing assignment does not copy a shared vector
            if src.type_code() != col.type_code() {
                return Err(QError::Type);
            }
            Rc::make_mut(col).assign(&pos, &src)
        }
        Value::List(items) => {
            let new = list_source(val, scalar, pos.len())?;
            // O(size of what goes in): shared lists are visited once
            new.iter().try_for_each(|x| x.check_nesting(1))?;
            check_list_size_after(items, &pos, &new)?;
            let list = Rc::make_mut(items);
            for (k, &p) in pos.iter().enumerate() {
                list[p] = if new.len() == 1 {
                    new[0].clone()
                } else {
                    new[k].clone()
                };
            }
            if is_one_atom_type(list) {
                *target = Value::from_items(std::mem::take(list));
            }
            Ok(())
        }
        Value::Atom(_) => unreachable!("atoms are rejected above"),
    }
}

/// The positions an index names (long or boolean atoms, as an atom, a vector or a general
/// list), each checked against `len` (`'length`); and whether the index was a single atom.
fn index_positions(idx: &Value, len: usize) -> QResult<(Vec<usize>, bool)> {
    Ok(match idx {
        Value::Atom(a) => (checked(len, std::iter::once(position(a)?))?, true),
        Value::Vector(c) => match &**c {
            Column::Long(v) => (checked(len, v.iter().copied())?, false),
            Column::Bool(v) => (checked(len, v.iter().map(|&b| i64::from(b)))?, false),
            _ => return Err(QError::Type),
        },
        // a general list of long and boolean atoms indexes like a vector of them
        Value::List(items) => {
            let each = items.iter().map(|x| match x {
                Value::Atom(a) => position(a),
                _ => Err(QError::Type),
            });
            let positions = each.collect::<QResult<Vec<i64>>>()?;
            (checked(len, positions.into_iter())?, false)
        }
    })
}

/// `positions` as indexes into `len` items (`'length` past them), in a vector sized up front.
fn checked(len: usize, positions: impl ExactSizeIterator<Item = i64>) -> QResult<Vec<usize>> {
    let mut out = Vec::with_capacity(positions.len());
    for p in positions {
        out.push(
            usize::try_from(p)
                .ok()
                .filter(|&p| p < len)
                .ok_or(QError::Length)?,
        );
    }
    Ok(out)
}

/// What goes into a vector: an atom, or one item per position (`count`), as a column.
fn vector_source(val: &Value, scalar: bool, count: usize) -> QResult<Cow<'_, Column>> {
    match val {
        Value::Atom(a) => Column::from_atoms(std::slice::from_ref(a))
            .map(Cow::Owned)
            .ok_or(QError::Type),
        _ if scalar => Err(QError::Type),
        Value::Vector(c) if c.len() == count => Ok(Cow::Borrowed(&**c)),
        Value::List(items) if items.len() == count => {
            let atoms: Option<Vec<Atom>> = items
                .iter()
                .map(|x| match x {
                    Value::Atom(a) => Some(a.clone()),
                    _ => None,
                })
                .collect();
            atoms
                .as_deref()
                .and_then(Column::from_atoms)
                .map(Cow::Owned)
                .ok_or(QError::Type)
        }
        _ => Err(QError::Length),
    }
}

/// What goes into a general list: one item per position (`count`), or a single item
/// broadcast.
fn list_source(val: &Value, scalar: bool, count: usize) -> QResult<Vec<Value>> {
    match val {
        Value::Atom(_) => Ok(vec![val.clone()]),
        _ if scalar => Ok(vec![val.clone()]),
        Value::Vector(c) if c.len() == count => Ok(c.atoms()),
        Value::List(l) if l.len() == count => Ok(l.to_vec()),
        _ => Err(QError::Length),
    }
}

/// `'limit` unless the list stays within `MAX_LOGICAL_ITEMS` after `new` replaces the items at
/// `pos`, and unless the statement's value (every position read back) does too.
fn check_list_size_after(items: &[Value], pos: &[usize], new: &[Value]) -> QResult<()> {
    // The list's size after the change: what it holds now, minus the items replaced
    // (the last value written to a position wins), plus the items that replace them.
    // An atom is the smallest item (size 1), so replacing items by atoms cannot grow
    // the list, and that common case skips the walk. Sharing is memoised: linear in
    // the distinct lists, never in the paths.
    let mut sizer = Sizer::default();
    let room = MAX_VALUE_DEPTH;
    let broadcast = new.len() == 1;
    let non_atom = new.iter().any(|x| !matches!(x, Value::Atom(_)));
    // the value index written last to each position; a broadcast single value needs none
    // unless the walk below visits each replaced position once
    let mut last = std::collections::HashMap::new();
    if non_atom || !broadcast {
        for (k, &p) in pos.iter().enumerate() {
            last.insert(p, if broadcast { 0 } else { k });
        }
    }
    if non_atom {
        let mut total = items
            .iter()
            .fold(1u64, |n, x| n.saturating_add(sizer.size(x, room)));
        if total != u64::MAX {
            for (&p, &k) in &last {
                total -= sizer.size(&items[p], room);
                total = total.saturating_add(sizer.size(&new[k], room));
            }
        }
        if total > MAX_LOGICAL_ITEMS as u64 {
            return Err(QError::too_many_items(MAX_LOGICAL_ITEMS));
        }
    }
    // The statement's value reads every position back, a repeated one once per repetition.
    // When every read-back item is an atom of one column type, it collapses to a typed vector
    // (bounded by `MAX_ELEMS`), matching the read path; otherwise it is a general list.
    if read_back_is_vector(pos, new, broadcast, &last) {
        checked_len(index_as_long(pos.len()))?;
        return Ok(());
    }
    let read_back = pos.iter().fold(1u64, |n, &p| {
        let item = if broadcast { &new[0] } else { &new[last[&p]] };
        n.saturating_add(sizer.size(item, room))
    });
    if read_back > MAX_LOGICAL_ITEMS as u64 {
        return Err(QError::too_many_items(MAX_LOGICAL_ITEMS));
    }
    Ok(())
}

fn is_column_atom(a: &Atom) -> bool {
    matches!(
        a,
        Atom::Boolean(_) | Atom::Integer(_) | Atom::Float(_) | Atom::Character(_) | Atom::Symbol(_)
    )
}

fn read_back_is_vector(
    pos: &[usize],
    new: &[Value],
    broadcast: bool,
    last: &std::collections::HashMap<usize, usize>,
) -> bool {
    if pos.is_empty() {
        return false;
    }
    if broadcast {
        return matches!(&new[0], Value::Atom(a) if is_column_atom(a));
    }
    let mut kind: Option<i8> = None;
    last.values().all(|&k| match &new[k] {
        Value::Atom(a) if is_column_atom(a) => *kind.get_or_insert(a.type_code()) == a.type_code(),
        _ => false,
    })
}

/// Whether every item is an atom of one type, which is when a list collapses to a vector.
fn is_one_atom_type(items: &[Value]) -> bool {
    let Some(Value::Atom(first)) = items.first() else {
        return false;
    };
    let kind = std::mem::discriminant(first);
    items
        .iter()
        .all(|x| matches!(x, Value::Atom(a) if std::mem::discriminant(a) == kind))
}
