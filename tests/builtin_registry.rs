use oxidedb::language::builtins::{all, lookup, Builtin, BuiltinDef};
use oxidedb::language::interpreter::Interpreter;
use oxidedb::types::column::Column;
use oxidedb::{Atom, QError, Value};
use std::collections::HashSet;
use std::rc::Rc;

fn int(n: i64) -> Value {
    Value::Atom(Atom::Integer(n))
}

#[test]
fn registered_names_are_distinct() {
    let mut seen = HashSet::new();
    for def in all() {
        assert!(seen.insert(def.name), "duplicate builtin {}", def.name);
    }
    assert!(!seen.is_empty());
}

#[test]
fn lookup_round_trips_name_and_arity() {
    for def in all() {
        let found: Builtin =
            lookup(def.name).unwrap_or_else(|| panic!("{} is not registered", def.name));
        assert_eq!(found, def);
        assert_eq!(found.name, def.name);
        assert_eq!(found.arity, def.arity);
        assert!(found.arity >= 1, "{} has zero arity", def.name);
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
    for def in all() {
        assert_eq!(def.call(&[]), Err(QError::Rank), "{}[]", def.name);
        let too_many = vec![int(1); def.arity + 1];
        assert_eq!(
            def.call(&too_many),
            Err(QError::Rank),
            "{} with {} args",
            def.name,
            def.arity + 1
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
    for def in all() {
        let mut i = Interpreter::new();
        assert_eq!(
            i.eval_line(&format!("{}:5", def.name)),
            Err(QError::parse(format!(
                "cannot assign to builtin {}",
                def.name
            ))),
            "{}",
            def.name
        );
    }
}
