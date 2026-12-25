//! `Hash` and a total `Ord` for `Atom`, `Column` and `Value`, consistent with the custom `Eq`.
//! The null rows were run in q 4.1 (issue #107 verification comment):
//! `0N=0N`, `0n=0n`, `0f=-0f` are `1b`; `asc 0N 1 -5` is `0N -5 1`; `asc 0n 1 -5f` is `0n -5 1f`.

use chrono::{NaiveDate, NaiveTime, TimeZone, Utc};
use oxidedb::types::sym::Sym;
use oxidedb::{Atom, Column, Interpreter, Value};
use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

fn hash_of<T: Hash>(x: &T) -> u64 {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

fn long(n: i64) -> Atom {
    Atom::Integer(n)
}

fn float(x: f64) -> Atom {
    Atom::Float(x)
}

fn vec_of(c: Column) -> Value {
    Value::Vector(Rc::new(c))
}

fn list(items: Vec<Value>) -> Value {
    Value::List(Rc::new(items))
}

fn atoms() -> Vec<Atom> {
    let date = NaiveDate::from_ymd_opt(2024, 1, 2).unwrap();
    let time = NaiveTime::from_hms_opt(3, 4, 5).unwrap();
    vec![
        Atom::Boolean(false),
        Atom::Boolean(true),
        long(i64::MIN),
        long(-5),
        long(0),
        long(1),
        long(i64::MAX),
        float(f64::NAN),
        float(-f64::NAN),
        float(f64::NEG_INFINITY),
        float(-5.0),
        float(-0.0),
        float(0.0),
        float(1.0),
        float(f64::INFINITY),
        Atom::Character(' '),
        Atom::Character('a'),
        Atom::Character('b'),
        Atom::Symbol(Sym::NULL),
        Atom::from("a"),
        Atom::from("b"),
        Atom::Date(date),
        Atom::Date(date.succ_opt().unwrap()),
        Atom::NullDate,
        Atom::Time(time),
        Atom::NullTime,
        Atom::Timestamp(Utc.timestamp_opt(0, 0).unwrap()),
        Atom::NullTimestamp,
    ]
}

fn values() -> Vec<Value> {
    let mut out: Vec<Value> = atoms().into_iter().map(Value::Atom).collect();
    out.extend([
        vec_of(Column::Bool(vec![])),
        vec_of(Column::Long(vec![])),
        vec_of(Column::Float(vec![])),
        vec_of(Column::Char(vec![])),
        vec_of(Column::Sym(vec![])),
        vec_of(Column::Long(vec![i64::MIN, 1, -5])),
        vec_of(Column::Long(vec![i64::MIN, 1])),
        vec_of(Column::Float(vec![f64::NAN, 1.0, -5.0])),
        vec_of(Column::Float(vec![-f64::NAN, 1.0, -5.0])),
        vec_of(Column::Float(vec![-0.0])),
        vec_of(Column::Float(vec![0.0])),
        vec_of(Column::Bool(vec![true, false])),
        vec_of(Column::Char(vec!['a', 'b'])),
        vec_of(Column::Sym(vec![Sym::intern("a"), Sym::NULL])),
        list(vec![]),
        list(vec![Value::Atom(long(1)), Value::Atom(float(f64::NAN))]),
        list(vec![Value::Atom(long(1)), Value::Atom(float(-f64::NAN))]),
        list(vec![Value::Atom(long(1)), Value::Atom(Atom::from("a"))]),
        list(vec![Value::Atom(long(1))]),
        list(vec![
            list(vec![Value::Atom(float(0.0)), vec_of(Column::Long(vec![]))]),
            Value::Atom(Atom::NullDate),
        ]),
        list(vec![
            list(vec![Value::Atom(float(-0.0)), vec_of(Column::Long(vec![]))]),
            Value::Atom(Atom::NullDate),
        ]),
    ]);
    out
}

#[test]
fn equal_atoms_hash_equal() {
    let all = atoms();
    for a in &all {
        for b in &all {
            if a == b {
                assert_eq!(hash_of(a), hash_of(b), "{a:?} vs {b:?}");
            }
        }
    }
    assert_eq!(hash_of(&float(f64::NAN)), hash_of(&float(-f64::NAN)));
    assert_eq!(hash_of(&float(0.0)), hash_of(&float(-0.0)));
}

#[test]
fn equal_values_hash_equal() {
    let all = values();
    for a in &all {
        for b in &all {
            if a == b {
                assert_eq!(hash_of(a), hash_of(b), "{a:?} vs {b:?}");
            }
        }
    }
}

#[test]
fn equal_columns_hash_equal() {
    let nan = Column::Float(vec![f64::NAN, 0.0]);
    let other_nan = Column::Float(vec![-f64::NAN, -0.0]);
    assert_eq!(nan, other_nan);
    assert_eq!(hash_of(&nan), hash_of(&other_nan));
}

#[test]
fn unequal_values_mostly_hash_apart() {
    // A hash that ignored its input would pass the tests above; the sample has no collisions.
    let all = values();
    let hashes: HashSet<u64> = all.iter().map(hash_of).collect();
    let distinct = all
        .iter()
        .enumerate()
        .filter(|(i, v)| !all[..*i].contains(v))
        .count();
    assert_eq!(hashes.len(), distinct);
}

fn assert_total_order<T: Ord + std::fmt::Debug>(all: &[T]) {
    for a in all {
        assert_eq!(a.cmp(a), Ordering::Equal, "{a:?}");
        for b in all {
            assert_eq!(a.cmp(b), b.cmp(a).reverse(), "{a:?} vs {b:?}");
            assert_eq!(a.partial_cmp(b), Some(a.cmp(b)));
            for c in all {
                if a.cmp(b) != Ordering::Greater && b.cmp(c) != Ordering::Greater {
                    assert_ne!(a.cmp(c), Ordering::Greater, "{a:?} {b:?} {c:?}");
                }
            }
        }
    }
}

#[test]
fn atom_order_is_total() {
    assert_total_order(&atoms());
}

#[test]
fn value_order_is_total() {
    assert_total_order(&values());
}

#[test]
fn column_order_is_total() {
    let cols: Vec<Column> = values()
        .into_iter()
        .filter_map(|v| match v {
            Value::Vector(c) => Some((*c).clone()),
            _ => None,
        })
        .collect();
    assert_total_order(&cols);
}

#[test]
fn order_agrees_with_eq() {
    let all = values();
    for a in &all {
        for b in &all {
            assert_eq!(a.cmp(b) == Ordering::Equal, a == b, "{a:?} vs {b:?}");
        }
    }
    let atoms = atoms();
    for a in &atoms {
        for b in &atoms {
            assert_eq!(a.cmp(b) == Ordering::Equal, a == b, "{a:?} vs {b:?}");
        }
    }
}

#[test]
fn long_null_sorts_lowest() {
    // q 4.1: asc 0N 1 -5 is 0N -5 1
    let mut v = [long(i64::MIN), long(1), long(-5)];
    v.sort();
    assert_eq!(v, [long(i64::MIN), long(-5), long(1)]);
}

#[test]
fn float_null_sorts_lowest() {
    // q 4.1: asc 0n 1 -5f is 0n -5 1f
    let mut v = [
        float(1.0),
        float(f64::NAN),
        float(-5.0),
        float(f64::NEG_INFINITY),
    ];
    v.sort();
    assert!(matches!(v[0], Atom::Float(x) if x.is_nan()));
    assert_eq!(v[1..], [float(f64::NEG_INFINITY), float(-5.0), float(1.0)]);
}

#[test]
fn negative_zero_ties_with_zero() {
    // q 4.1: 0f=-0f is 1b
    assert_eq!(float(-0.0).cmp(&float(0.0)), Ordering::Equal);
}

#[test]
fn atom_order_agrees_with_less_than() {
    let mut i = Interpreter::new();
    let cases = [
        ("0N", "5"),
        ("0n", "-0w"),
        ("-5f", "1f"),
        ("`a", "`b"),
        ("`", "`a"),
        ("\"a\"", "\"b\""),
        ("0b", "1b"),
        ("-0w", "0w"),
    ];
    for (l, r) in cases {
        let lt = i.eval_line(&format!("{l}<{r}")).unwrap().unwrap();
        let (a, b) = (value_of(&mut i, l), value_of(&mut i, r));
        assert_eq!(
            lt,
            Value::Atom(Atom::Boolean(a.cmp(&b) == Ordering::Less)),
            "{l} < {r}"
        );
    }
}

fn value_of(i: &mut Interpreter, src: &str) -> Atom {
    match i.eval_line(src).unwrap().unwrap() {
        Value::Atom(a) => a,
        other => panic!("{src} is {other:?}"),
    }
}

#[test]
fn vectors_order_lexicographically_then_by_length() {
    let a = Column::Long(vec![1, 2]);
    let b = Column::Long(vec![1, 2, 0]);
    let c = Column::Long(vec![1, 3]);
    assert!(a < b && b < c);
    assert!(Column::Long(vec![i64::MIN]) < Column::Long(vec![-5]));
}

#[test]
fn nested_lists_order_item_by_item() {
    let a = list(vec![Value::Atom(long(1)), list(vec![Value::Atom(long(2))])]);
    let b = list(vec![Value::Atom(long(1)), list(vec![Value::Atom(long(3))])]);
    assert!(a < b);
}

#[test]
fn values_work_as_hash_set_keys() {
    let set: HashSet<Value> = [
        Value::Atom(float(f64::NAN)),
        Value::Atom(float(-f64::NAN)),
        Value::Atom(float(0.0)),
        Value::Atom(float(-0.0)),
    ]
    .into_iter()
    .collect();
    assert_eq!(set.len(), 2);
}
