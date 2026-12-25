use crate::types::atom::Atom;
use crate::types::value::Value;

/// `x~y`: whole-value equality as one boolean atom, so it never errors on shape or type.
pub(super) fn dyad(left: &Value, right: &Value) -> Value {
    Value::Atom(Atom::Boolean(left == right))
}
