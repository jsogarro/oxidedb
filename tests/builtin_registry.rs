use oxidedb::language::builtins::{lookup, Builtin, BuiltinDef};
use oxidedb::language::interpreter::Interpreter;
use oxidedb::types::column::Column;
use oxidedb::{Atom, QError, Value};
use std::rc::Rc;

const NAMES: [&str; 11] = [
    "til", "count", "neg", "enlist", "first", "last", "reverse", "where", "null", "not", "raze",
];

fn int(n: i64) -> Value {
    Value::Atom(Atom::Integer(n))
}

#[test]
fn lookup_round_trips_name_and_arity() {
    for name in NAMES {
        let def: Builtin = lookup(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(def.name, name);
        assert_eq!(def.name(), name);
        assert_eq!(def.arity, 1);
        assert_eq!(def.arity(), 1);
        assert_eq!(lookup(def.name), Some(def));
    }
}

#[test]
fn registry_entries_are_static_data() {
    let def: &'static BuiltinDef = lookup("til").unwrap();
    let raw: fn(&[Value]) -> Result<Value, QError> = def.call;
    assert_eq!(
        raw(&[int(2)]),
        Ok(Value::Vector(Rc::new(Column::Long(vec![0, 1]))))
    );
}

#[test]
fn call_checks_the_arity_before_the_function_runs() {
    for name in NAMES {
        let def = lookup(name).unwrap();
        assert_eq!(def.call(&[]), Err(QError::Rank), "{name}[]");
        assert_eq!(
            def.call(&[int(1), int(2)]),
            Err(QError::Rank),
            "{name}[1;2]"
        );
    }
}

#[test]
fn builtins_compare_by_name() {
    assert_eq!(lookup("til"), lookup("til"));
    assert_ne!(lookup("til"), lookup("count"));
    assert_eq!(lookup("nope"), None);
}

#[test]
fn every_registered_name_is_refused_as_an_assignment_target() {
    for name in NAMES {
        let mut i = Interpreter::new();
        assert_eq!(
            i.eval_line(&format!("{name}:5")),
            Err(QError::parse(format!("cannot assign to builtin {name}"))),
            "{name}"
        );
    }
}
