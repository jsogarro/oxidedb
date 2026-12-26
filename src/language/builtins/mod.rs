//! Named builtin functions. A family file lists its builtins as `BuiltinDef` data; `lookup`
//! searches the families in order, so adding a builtin touches only its family file.

mod agg;
mod cast;
mod core;
mod list;
mod set;
mod sort;

use crate::error::{QError, QResult};
use crate::types::value::Value;
use std::fmt;

pub struct BuiltinDef {
    pub name: &'static str,
    pub arity: usize,
    pub call: fn(&[Value]) -> QResult<Value>,
}

/// A registry entry. Names are unique, so entries compare by name.
pub type Builtin = &'static BuiltinDef;

const FAMILIES: [&[BuiltinDef]; 6] = [
    core::DEFS,
    list::DEFS,
    agg::DEFS,
    sort::DEFS,
    set::DEFS,
    cast::DEFS,
];

impl PartialEq for BuiltinDef {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl fmt::Debug for BuiltinDef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

impl BuiltinDef {
    const fn new(name: &'static str, arity: usize, call: fn(&[Value]) -> QResult<Value>) -> Self {
        Self { name, arity, call }
    }

    /// `'rank` when `args` does not match the arity.
    pub fn call(&self, args: &[Value]) -> QResult<Value> {
        if args.len() != self.arity {
            return Err(QError::Rank);
        }
        (self.call)(args)
    }
}

pub fn all() -> impl Iterator<Item = Builtin> {
    FAMILIES.into_iter().flatten()
}

pub fn lookup(name: &str) -> Option<Builtin> {
    all().find(|def| def.name == name)
}

/// Call the builtin `name`; an unknown name is `'name (Undefined variable)`.
pub fn call(name: &str, args: &[Value]) -> QResult<Value> {
    lookup(name)
        .ok_or_else(|| QError::Undefined(name.to_string()))?
        .call(args)
}
