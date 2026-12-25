use super::display::write_escaped;
use super::sym::Sym;
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone)]
pub enum Atom {
    // Basic numeric types
    Boolean(bool),
    Integer(i64),
    Float(f64),
    Character(char),

    // Temporal types
    Date(NaiveDate),
    Time(NaiveTime),
    Timestamp(DateTime<Utc>),

    // String/Symbol
    Symbol(Sym),

    // Typed temporal nulls. Long/float/char/symbol nulls are sentinels:
    // `Integer(i64::MIN)`, `Float(NaN)`, `Character(' ')`, `Symbol(Sym::NULL)`.
    NullDate,
    NullTime,
    NullTimestamp,
}

/// Float equality where null equals null: `NaN == NaN`, while `0f == -0f`.
pub(crate) fn float_eq(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

/// Null sorts below everything, including -0w, and equals itself; `0f` and `-0f` tie.
pub(crate) fn float_order(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b)
        .unwrap_or_else(|| b.is_nan().cmp(&a.is_nan()))
}

/// The bits `float_eq` equates identically: every NaN as one value, `-0f` as `0f`.
pub(crate) fn float_key(x: f64) -> u64 {
    let canonical = if x.is_nan() {
        f64::NAN
    } else if x == 0.0 {
        0.0
    } else {
        x
    };
    canonical.to_bits()
}

pub(crate) fn hash_float<H: Hasher>(x: f64, state: &mut H) {
    float_key(x).hash(state);
}

/// Nulls compare equal (`0n` equals `0n`), unlike derived IEEE equality.
impl PartialEq for Atom {
    fn eq(&self, other: &Atom) -> bool {
        use Atom::*;
        match (self, other) {
            (Boolean(a), Boolean(b)) => a == b,
            (Integer(a), Integer(b)) => a == b,
            (Float(a), Float(b)) => float_eq(*a, *b),
            (Character(a), Character(b)) => a == b,
            (Date(a), Date(b)) => a == b,
            (Time(a), Time(b)) => a == b,
            (Timestamp(a), Timestamp(b)) => a == b,
            (Symbol(a), Symbol(b)) => a == b,
            (NullDate, NullDate) | (NullTime, NullTime) | (NullTimestamp, NullTimestamp) => true,
            // Exhaustive on the left operand, so a new variant must be decided here.
            (
                Boolean(_) | Integer(_) | Float(_) | Character(_) | Date(_) | Time(_)
                | Timestamp(_) | Symbol(_) | NullDate | NullTime | NullTimestamp,
                _,
            ) => false,
        }
    }
}

impl Eq for Atom {}

/// Atoms of one type order by value, with the typed null lowest (as in `ops/compare.rs`);
/// atoms of different types order by type code, which `==` already keeps apart.
impl Ord for Atom {
    fn cmp(&self, other: &Atom) -> Ordering {
        let by_type = self.type_code().cmp(&other.type_code());
        if by_type != Ordering::Equal {
            return by_type;
        }
        match (self, other) {
            (Atom::Boolean(a), Atom::Boolean(b)) => a.cmp(b),
            (Atom::Integer(a), Atom::Integer(b)) => a.cmp(b),
            (Atom::Float(a), Atom::Float(b)) => float_order(*a, *b),
            (Atom::Character(a), Atom::Character(b)) => a.cmp(b),
            (Atom::Symbol(a), Atom::Symbol(b)) if a == b => Ordering::Equal,
            (Atom::Symbol(a), Atom::Symbol(b)) => a.as_str().cmp(b.as_str()),
            (Atom::Date(a), Atom::Date(b)) => a.cmp(b),
            (Atom::Time(a), Atom::Time(b)) => a.cmp(b),
            (Atom::Timestamp(a), Atom::Timestamp(b)) => a.cmp(b),
            // A temporal null shares its type code with the type's values and sorts below them.
            (
                Atom::NullDate | Atom::NullTime | Atom::NullTimestamp,
                Atom::Date(_) | Atom::Time(_) | Atom::Timestamp(_),
            ) => Ordering::Less,
            (
                Atom::Date(_) | Atom::Time(_) | Atom::Timestamp(_),
                Atom::NullDate | Atom::NullTime | Atom::NullTimestamp,
            ) => Ordering::Greater,
            _ => Ordering::Equal,
        }
    }
}

impl PartialOrd for Atom {
    fn partial_cmp(&self, other: &Atom) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Hash for Atom {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // the null temporals take the variant tag only, matching `==`
        std::mem::discriminant(self).hash(state);
        match self {
            Atom::Boolean(a) => a.hash(state),
            Atom::Integer(a) => a.hash(state),
            Atom::Float(a) => hash_float(*a, state),
            Atom::Character(a) => a.hash(state),
            Atom::Date(a) => a.hash(state),
            Atom::Time(a) => a.hash(state),
            Atom::Timestamp(a) => a.hash(state),
            Atom::Symbol(a) => a.hash(state),
            Atom::NullDate | Atom::NullTime | Atom::NullTimestamp => {}
        }
    }
}

impl Atom {
    pub fn type_code(&self) -> i8 {
        match self {
            Atom::Boolean(_) => -1,
            Atom::Integer(_) => -7,
            Atom::Float(_) => -9,
            Atom::Character(_) => -10,
            Atom::Date(_) | Atom::NullDate => -14,
            Atom::Time(_) | Atom::NullTime => -19,
            Atom::Timestamp(_) | Atom::NullTimestamp => -12,
            Atom::Symbol(_) => -11,
        }
    }

    pub fn is_null(&self) -> bool {
        match self {
            Atom::Integer(i) => *i == i64::MIN,
            Atom::Float(f) => f.is_nan(),
            Atom::Character(c) => *c == ' ',
            Atom::Symbol(s) => *s == Sym::NULL,
            Atom::NullDate | Atom::NullTime | Atom::NullTimestamp => true,
            Atom::Boolean(_) | Atom::Date(_) | Atom::Time(_) | Atom::Timestamp(_) => false,
        }
    }

    /// The null of this atom's type (`0N`, `0n`, `` ` ``, ...); q has no boolean null, so
    /// a boolean gives `0b`.
    pub fn null_like(&self) -> Atom {
        match self {
            Atom::Boolean(_) => Atom::Boolean(false),
            Atom::Integer(_) => Atom::Integer(i64::MIN),
            Atom::Float(_) => Atom::Float(f64::NAN),
            Atom::Character(_) => Atom::Character(' '),
            Atom::Symbol(_) => Atom::Symbol(Sym::NULL),
            Atom::Date(_) | Atom::NullDate => Atom::NullDate,
            Atom::Time(_) | Atom::NullTime => Atom::NullTime,
            Atom::Timestamp(_) | Atom::NullTimestamp => Atom::NullTimestamp,
        }
    }

    pub fn as_boolean(&self) -> Option<bool> {
        match self {
            Atom::Boolean(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_integer(&self) -> Option<i64> {
        match self {
            Atom::Integer(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f64> {
        match self {
            Atom::Float(f) => Some(*f),
            Atom::Integer(i) => Some(*i as f64),
            _ => None,
        }
    }

    pub fn as_character(&self) -> Option<char> {
        match self {
            Atom::Character(c) => Some(*c),
            _ => None,
        }
    }

    pub fn as_symbol(&self) -> Option<&str> {
        match self {
            Atom::Symbol(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// q-style float digits, equivalent to C `%.7g` (q's default `\P 7`): exponent
/// form when the decimal exponent is < -4 or >= 7 (`1e-05`, `1.234568e+07`),
/// otherwise fixed with trailing zeros trimmed. The flag is true when the
/// result is integral and so takes the `f` suffix as an atom (`845f`).
pub(crate) fn float_digits(fl: f64) -> (String, bool) {
    let sci = format!("{:.6e}", fl);
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if !(-4..7).contains(&exp) {
        let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
        let sign = if exp < 0 { '-' } else { '+' };
        return (format!("{}e{}{:02}", mantissa, sign, exp.abs()), false);
    }
    let r: f64 = sci.parse().unwrap_or(fl);
    (r.to_string(), r.fract() == 0.0)
}

fn write_float(f: &mut fmt::Formatter, fl: f64) -> fmt::Result {
    let (digits, integral) = float_digits(fl);
    write!(f, "{}{}", digits, if integral { "f" } else { "" })
}

impl fmt::Display for Atom {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Atom::Boolean(b) => write!(f, "{}", if *b { "1b" } else { "0b" }),
            Atom::Integer(i64::MIN) => write!(f, "0N"),
            Atom::Integer(i64::MAX) => write!(f, "0W"),
            Atom::Integer(i) if *i == -i64::MAX => write!(f, "-0W"),
            Atom::Integer(i) => write!(f, "{}", i),
            Atom::Float(fl) if fl.is_nan() => write!(f, "0n"),
            Atom::Float(fl) if fl.is_infinite() => {
                write!(f, "{}0w", if *fl < 0.0 { "-" } else { "" })
            }
            Atom::Float(fl) => write_float(f, *fl),
            Atom::Character(c) => {
                f.write_str("\"")?;
                write_escaped(f, *c)?;
                f.write_str("\"")
            }
            Atom::Date(d) => write!(f, "{}", d.format("%Y.%m.%d")),
            Atom::Time(t) => write!(f, "{}", t.format("%H:%M:%S.%3f")),
            Atom::Timestamp(ts) => write!(f, "{}", ts.format("%Y.%m.%dD%H:%M:%S.%9f")),
            Atom::Symbol(s) => write!(f, "{}", s),
            Atom::NullDate => write!(f, "0Nd"),
            Atom::NullTime => write!(f, "0Nt"),
            Atom::NullTimestamp => write!(f, "0Np"),
        }
    }
}

impl From<bool> for Atom {
    fn from(b: bool) -> Self {
        Atom::Boolean(b)
    }
}

impl From<i64> for Atom {
    fn from(i: i64) -> Self {
        Atom::Integer(i)
    }
}

impl From<f64> for Atom {
    fn from(f: f64) -> Self {
        Atom::Float(f)
    }
}

impl From<char> for Atom {
    fn from(c: char) -> Self {
        Atom::Character(c)
    }
}

impl From<String> for Atom {
    fn from(s: String) -> Self {
        Atom::Symbol(Sym::intern(&s))
    }
}

impl From<&str> for Atom {
    fn from(s: &str) -> Self {
        Atom::Symbol(Sym::intern(s))
    }
}
