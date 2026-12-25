use super::BuiltinDef;
use crate::language::ops::cast;

pub const DEFS: &[BuiltinDef] = &[BuiltinDef {
    name: "string",
    arity: 1,
    call: |args| cast::string(&args[0]),
}];
