//! `x?y` and the membership machinery the set keywords share. Vector needles go through a hash
//! table built once per call; an atom needle against a typed haystack is one linear scan. A typed
//! haystack is read in place and keyed by a `u64` of its bits; only a general list hashes its
//! items as `Value`s.

use crate::error::{QError, QResult};
use crate::types::atom::{float_key, Atom};
use crate::types::column::{index_as_long, Column, MAX_ELEMS};
use crate::types::value::Value;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

/// The key a vector element is matched by: its bits, with a float as `Atom`'s `==` has it.
fn column_keys(c: &Column) -> Box<dyn Iterator<Item = u64> + '_> {
    match c {
        Column::Bool(v) => Box::new(v.iter().map(|&b| u64::from(b))),
        Column::Long(v) => Box::new(v.iter().map(|&n| n as u64)),
        Column::Float(v) => Box::new(v.iter().map(|&x| float_key(x))),
        Column::Char(v) => Box::new(v.iter().map(|&c| u64::from(c))),
        Column::Sym(v) => Box::new(v.iter().map(|s| u64::from(s.id()))),
    }
}

/// How many distinct keys to reserve a table for. A table that regrows from empty holds its old
/// and new buckets together at each doubling, so an all-distinct column is reserved whole; a
/// column that repeats keys grows from empty, as reserving its length would cost far more than
/// its distinct keys need. Judged from the first keys: later ones may still repeat or not.
fn distinct_hint(keys: impl Iterator<Item = u64>, len: usize) -> usize {
    const SAMPLE: usize = 1024;
    let mut seen = HashSet::with_capacity(SAMPLE.min(len));
    let sampled = keys.take(SAMPLE).filter(|&k| seen.insert(k)).count();
    if sampled == SAMPLE.min(len) {
        len
    } else {
        0
    }
}

/// The key of an atom a vector can hold.
fn atom_key(a: &Atom) -> u64 {
    match a {
        Atom::Boolean(b) => u64::from(*b),
        Atom::Integer(n) => *n as u64,
        Atom::Float(x) => float_key(*x),
        Atom::Character(c) => u64::from(*c),
        Atom::Symbol(s) => u64::from(s.id()),
        _ => unreachable!("a vector holds no other atom"),
    }
}

/// The keys of the needles of a vector haystack: an atom, a vector or a list of atoms.
fn needle_keys(v: &Value) -> Box<dyn Iterator<Item = u64> + '_> {
    match v {
        Value::Atom(a) => Box::new(std::iter::once(atom_key(a))),
        Value::Vector(c) => column_keys(c),
        Value::List(l) => Box::new(l.iter().filter_map(|x| match x {
            Value::Atom(a) => Some(atom_key(a)),
            _ => None,
        })),
    }
}

/// `'type` unless every item of `needles` has the atom type `t` of a typed haystack; an empty
/// typed vector is allowed only against an atom haystack (q: `"" in 1` is `` `boolean$() ``,
/// while `1 2 3?0#0f` is `'type`).
fn check_needle_type(t: i8, needles: &Value, allow_empty_vector: bool) -> QResult<()> {
    let same = match needles {
        Value::Atom(a) => a.type_code() == t,
        Value::Vector(c) => (allow_empty_vector && c.is_empty()) || -c.type_code() == t,
        Value::List(l) => l
            .iter()
            .all(|n| matches!(n, Value::Atom(a) if a.type_code() == t)),
    };
    if same {
        Ok(())
    } else {
        Err(QError::Type)
    }
}

/// The type of the atoms a typed haystack (an atom or a vector) holds; `None` for a general list.
fn held_type(haystack: &Value) -> Option<i8> {
    match haystack {
        Value::Atom(a) => Some(a.type_code()),
        Value::Vector(c) => Some(-c.type_code()),
        Value::List(_) => None,
    }
}

/// The items of `v` one at a time: a vector's elements are made as they are read, never stored.
fn each_item(v: &Value) -> Box<dyn Iterator<Item = Cow<'_, Value>> + '_> {
    match v {
        Value::Atom(_) => Box::new(std::iter::once(Cow::Borrowed(v))),
        Value::Vector(c) => Box::new((0..c.len()).map(|i| Cow::Owned(Value::Atom(c.get(i))))),
        Value::List(l) => Box::new(l.iter().map(Cow::Borrowed)),
    }
}

fn is_atom_list(v: &Value) -> bool {
    matches!(v, Value::List(l) if !l.is_empty() && l.iter().all(|i| matches!(i, Value::Atom(_))))
}

fn is_list_of_lists(v: &Value) -> bool {
    matches!(v, Value::List(l) if !l.is_empty() && l.iter().all(|i| !matches!(i, Value::Atom(_))))
}

/// q's type rule for looking `probe` up in `haystack`: a typed haystack
/// (an atom or a vector, even an empty one) only holds items of its own type, so any other needle is
/// `'type`; a general list matches any item.
fn check_needles(haystack: &Value, probe: &Value) -> QResult<()> {
    if let Some(t) = held_type(haystack) {
        check_needle_type(t, probe, matches!(haystack, Value::Atom(_)))?;
    }
    // q matches a whole vector or atom-list against the items of a list of lists, otherwise
    // item-wise; O cannot tell the two apart yet
    let nested =
        matches!(haystack, Value::List(l) if l.iter().any(|i| !matches!(i, Value::Atom(_))));
    if (nested && matches!(probe, Value::Vector(_)))
        || (is_list_of_lists(haystack) && is_atom_list(probe))
        || (is_atom_list(haystack) && is_list_of_lists(probe))
    {
        return Err(QError::Nyi("a vector against a list of lists".into()));
    }
    Ok(())
}

fn value_len(v: &Value) -> usize {
    match v {
        Value::Atom(_) => 1,
        Value::Vector(c) => c.len(),
        Value::List(l) => l.len(),
    }
}

/// Key a set by the needles and scan the haystack once, removing each needle as it is seen and
/// stopping once none remain.
fn unseen_needles<K: Eq + Hash>(
    haystack: impl Iterator<Item = K>,
    needles: impl Iterator<Item = K>,
    hint: usize,
) -> HashSet<K> {
    let mut unseen = HashSet::with_capacity(hint);
    for k in needles {
        unseen.insert(k);
    }
    if !unseen.is_empty() {
        for k in haystack {
            if unseen.remove(&k) && unseen.is_empty() {
                break;
            }
        }
    }
    unseen
}

/// Key a map by the needles (initialised to `miss`, the haystack's length) and scan the haystack
/// once, recording only the first position of each needle and stopping once all are resolved.
fn first_of_needles<K: Eq + Hash>(
    haystack: impl Iterator<Item = K>,
    needles: impl Iterator<Item = K>,
    hint: usize,
    miss: usize,
) -> HashMap<K, usize> {
    let mut first = HashMap::with_capacity(hint);
    for k in needles {
        first.insert(k, miss);
    }
    let mut remaining = first.len();
    if remaining > 0 {
        for (i, k) in haystack.enumerate() {
            if let Some(slot) = first.get_mut(&k) {
                if *slot == miss {
                    *slot = i;
                    remaining -= 1;
                    if remaining == 0 {
                        break;
                    }
                }
            }
        }
    }
    first
}

/// Which side keys the lookup table: fewer needles than haystack keys by the needles and scans
/// the haystack once; otherwise the table holds the haystack.
#[derive(Clone, Copy)]
enum KeySide {
    Needles,
    Haystack,
}

fn key_side(haystack_len: usize, probe_len: usize) -> KeySide {
    if probe_len < haystack_len {
        KeySide::Needles
    } else {
        KeySide::Haystack
    }
}

fn column_hint(c: &Column, probe: &Value, probe_len: usize, side: KeySide) -> usize {
    match side {
        KeySide::Needles => distinct_hint(needle_keys(probe), probe_len),
        KeySide::Haystack => distinct_hint(column_keys(c), c.len()),
    }
}

/// For each needle, whether `haystack` holds it; keys the table by whichever side `key_side` picks.
fn membership_many<K: Eq + Hash, IH: Iterator<Item = K>, IP: Iterator<Item = K>>(
    haystack_len: usize,
    probe_len: usize,
    haystack: impl FnOnce() -> IH,
    probe: impl Fn() -> IP,
    hint: impl FnOnce(KeySide) -> usize,
) -> Vec<bool> {
    let side = key_side(haystack_len, probe_len);
    match side {
        KeySide::Needles => {
            let unseen = unseen_needles(haystack(), probe(), hint(side));
            if unseen.is_empty() {
                return vec![true; probe_len];
            }
            probe().map(|k| !unseen.contains(&k)).collect()
        }
        KeySide::Haystack => {
            // inserted one by one: `collect` would reserve a slot per element, not per distinct one
            let mut set = HashSet::with_capacity(hint(side));
            for k in haystack() {
                set.insert(k);
            }
            probe().map(|k| set.contains(&k)).collect()
        }
    }
}

/// First index of each needle in `haystack`, or `haystack_len` when absent; keys the table by
/// whichever side `key_side` picks.
fn find_many<K: Eq + Hash, IH: Iterator<Item = K>, IP: Iterator<Item = K>>(
    haystack_len: usize,
    probe_len: usize,
    haystack: impl FnOnce() -> IH,
    probe: impl Fn() -> IP,
    hint: impl FnOnce(KeySide) -> usize,
) -> Vec<i64> {
    let side = key_side(haystack_len, probe_len);
    let miss = index_as_long(haystack_len);
    let first = match side {
        KeySide::Needles => first_of_needles(haystack(), probe(), hint(side), haystack_len),
        KeySide::Haystack => {
            let mut first = HashMap::with_capacity(hint(side));
            for (i, k) in haystack().enumerate() {
                first.entry(k).or_insert(i);
            }
            first
        }
    };
    probe()
        .map(|k| first.get(&k).copied().map_or(miss, index_as_long))
        .collect()
}

fn membership_column(c: &Column, probe: &Value) -> QResult<Vec<bool>> {
    check_needle_type(-c.type_code(), probe, false)?;
    if let Value::Atom(a) = probe {
        let key = atom_key(a);
        return Ok(vec![column_keys(c).any(|k| k == key)]);
    }
    let probe_len = value_len(probe);
    Ok(membership_many(
        c.len(),
        probe_len,
        || column_keys(c),
        || needle_keys(probe),
        |side| column_hint(c, probe, probe_len, side),
    ))
}

fn membership_general(haystack: &Value, probe: &Value) -> QResult<Vec<bool>> {
    check_needles(haystack, probe)?;
    if let (Value::Atom(a), Value::Vector(c)) = (haystack, probe) {
        if c.is_empty() {
            return Ok(Vec::new());
        }
        let key = atom_key(a);
        return Ok(column_keys(c).map(|k| k == key).collect());
    }
    Ok(membership_many(
        value_len(haystack),
        value_len(probe),
        || each_item(haystack),
        || each_item(probe),
        |_| 0,
    ))
}

/// For each needle, whether `haystack` holds it.
pub(crate) fn membership(haystack: &Value, probe: &Value) -> QResult<Vec<bool>> {
    match haystack {
        Value::Vector(c) => membership_column(c, probe),
        _ => membership_general(haystack, probe),
    }
}

/// `v` restricted to the items at `keep`, in order; a vector keeps its type even when empty.
pub(crate) fn select(v: &Value, keep: &[usize]) -> Value {
    match v {
        Value::Vector(c) => Value::Vector(Rc::new(c.permute(keep))),
        Value::List(l) => Value::from_items(keep.iter().map(|&i| l[i].clone()).collect()),
        Value::Atom(_) => Value::from_items(vec![v.clone(); keep.len()]),
    }
}

/// `'type` for an atom, which has no items to filter.
pub(crate) fn reject_atom(v: &Value) -> QResult<()> {
    match v {
        Value::Atom(_) => Err(QError::Type),
        _ => Ok(()),
    }
}

/// The first occurrence of each element across `a` then `b`, in order; `'domain` past `MAX_ELEMS`.
fn distinct_slices<T: Copy>(a: &[T], b: &[T], key: fn(T) -> u64) -> QResult<Vec<T>> {
    let hint = distinct_hint(a.iter().chain(b).map(|&x| key(x)), a.len().max(b.len()));
    let mut seen = HashSet::with_capacity(hint);
    let mut out = Vec::with_capacity(hint);
    for &x in a.iter().chain(b) {
        if seen.insert(key(x)) {
            if out.len() == MAX_ELEMS {
                return Err(QError::Domain);
            }
            out.push(x);
        }
    }
    Ok(out)
}

/// The first occurrence of each element, in order.
fn distinct_column(c: &Column) -> QResult<Column> {
    match c {
        Column::Bool(v) => distinct_slices(v, &[], u64::from).map(Column::Bool),
        Column::Long(v) => distinct_slices(v, &[], |n| n as u64).map(Column::Long),
        Column::Float(v) => distinct_slices(v, &[], float_key).map(Column::Float),
        Column::Char(v) => distinct_slices(v, &[], u64::from).map(Column::Char),
        Column::Sym(v) => distinct_slices(v, &[], |s| u64::from(s.id())).map(Column::Sym),
    }
}

/// The first occurrence of each element across two same-typed columns, in order; `None` if their
/// types differ.
pub(crate) fn distinct_pair(a: &Column, b: &Column) -> Option<QResult<Column>> {
    Some(match (a, b) {
        (Column::Bool(x), Column::Bool(y)) => distinct_slices(x, y, u64::from).map(Column::Bool),
        (Column::Long(x), Column::Long(y)) => distinct_slices(x, y, |n| n as u64).map(Column::Long),
        (Column::Float(x), Column::Float(y)) => distinct_slices(x, y, float_key).map(Column::Float),
        (Column::Char(x), Column::Char(y)) => distinct_slices(x, y, u64::from).map(Column::Char),
        (Column::Sym(x), Column::Sym(y)) => {
            distinct_slices(x, y, |s| u64::from(s.id())).map(Column::Sym)
        }
        _ => return None,
    })
}

pub(crate) fn distinct(v: &Value) -> QResult<Value> {
    match v {
        Value::Atom(_) => Err(QError::Type),
        Value::Vector(c) => Ok(Value::Vector(Rc::new(distinct_column(c)?))),
        Value::List(l) => {
            let mut seen = HashSet::new();
            let keep: Vec<usize> = (0..l.len()).filter(|&i| seen.insert(&l[i])).collect();
            // release the table before `select` clones the kept items (tests/peak_memory.rs)
            drop(seen);
            Ok(select(v, &keep))
        }
    }
}

fn find_column(c: &Column, right: &Value) -> QResult<Value> {
    check_needle_type(-c.type_code(), right, false)?;
    if let Value::Atom(a) = right {
        let key = atom_key(a);
        let at = column_keys(c).position(|k| k == key).unwrap_or(c.len());
        return Ok(Value::Atom(Atom::Integer(index_as_long(at))));
    }
    let probe_len = value_len(right);
    let out = find_many(
        c.len(),
        probe_len,
        || column_keys(c),
        || needle_keys(right),
        |side| column_hint(c, right, probe_len, side),
    );
    Ok(Value::Vector(Rc::new(Column::Long(out))))
}

fn find_list(left: &Value, l: &[Value], right: &Value) -> QResult<Value> {
    check_needles(left, right)?;
    if let Value::Atom(_) = right {
        let at = l.iter().position(|item| item == right).unwrap_or(l.len());
        return Ok(Value::Atom(Atom::Integer(index_as_long(at))));
    }
    let out = find_many(
        l.len(),
        value_len(right),
        || l.iter().map(Cow::Borrowed),
        || each_item(right),
        |_| 0,
    );
    Ok(Value::Vector(Rc::new(Column::Long(out))))
}

/// `x?y`: the index of each item of `y` in `x`, or `count x` when absent.
pub(super) fn dyad(left: &Value, right: &Value) -> QResult<Value> {
    match left {
        Value::Atom(_) => Err(QError::Nyi("roll".into())),
        Value::Vector(c) => find_column(c, right),
        Value::List(l) => find_list(left, l, right),
    }
}
