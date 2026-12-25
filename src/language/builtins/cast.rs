use super::BuiltinDef;
use crate::language::ops::cast;

pub const DEFS: &[BuiltinDef] = &[BuiltinDef::new("string", 1, |args| cast::string(&args[0]))];
