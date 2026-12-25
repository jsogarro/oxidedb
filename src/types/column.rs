use super::atom::{float_eq, float_order, hash_float, Atom};
use super::sym::Sym;
use super::value::Value;
use crate::error::{QError, QResult};
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

/// Largest element count a single operation (`til`, take, join) may produce.
/// It bounds elements, not bytes: 80 MB of longs, but a general-list result
/// costs several times more per element.
pub const MAX_ELEMS: usize = 10_000_000;

/// Validate a requested element count: `0..=MAX_ELEMS`, else `'domain`.
pub fn checked_len(n: i64) -> QResult<usize> {
    usize::try_from(n)
        .ok()
        .filter(|&n| n <= MAX_ELEMS)
        .ok_or(QError::Domain)
}

/// Convert an index or length to a q long; counts are capped at `MAX_ELEMS`, so it cannot saturate.
pub fn index_as_long(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// A typed vector. Mixed data is never a `Column`.
#[derive(Debug, Clone)]
pub enum Column {
    Bool(Vec<bool>),
    Long(Vec<i64>),
    Float(Vec<f64>),
    Char(Vec<char>),
    Sym(Vec<Sym>),
}

/// Element-wise equality; a float `0n` equals `0n`.
impl PartialEq for Column {
    fn eq(&self, other: &Column) -> bool {
        match (self, other) {
            (Column::Bool(a), Column::Bool(b)) => a == b,
            (Column::Long(a), Column::Long(b)) => a == b,
            (Column::Float(a), Column::Float(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| float_eq(*x, *y))
            }
            (Column::Char(a), Column::Char(b)) => a == b,
            (Column::Sym(a), Column::Sym(b)) => a == b,
            (
                Column::Bool(_)
                | Column::Long(_)
                | Column::Float(_)
                | Column::Char(_)
                | Column::Sym(_),
                _,
            ) => false,
        }
    }
}

impl Eq for Column {}

/// Vectors of one type order element by element (typed null lowest, as in `ops/compare.rs`),
/// a prefix before its extension; vectors of different types order by type code.
impl Ord for Column {
    fn cmp(&self, other: &Column) -> Ordering {
        match (self, other) {
            (Column::Bool(a), Column::Bool(b)) => a.cmp(b),
            (Column::Long(a), Column::Long(b)) => a.cmp(b),
            (Column::Float(a), Column::Float(b)) => a
                .iter()
                .zip(b)
                .map(|(x, y)| float_order(*x, *y))
                .find(|o| o.is_ne())
                .unwrap_or_else(|| a.len().cmp(&b.len())),
            (Column::Char(a), Column::Char(b)) => a.cmp(b),
            (Column::Sym(a), Column::Sym(b)) => a
                .iter()
                .zip(b)
                .map(|(x, y)| Atom::Symbol(*x).cmp(&Atom::Symbol(*y)))
                .find(|o| o.is_ne())
                .unwrap_or_else(|| a.len().cmp(&b.len())),
            _ => self.type_code().cmp(&other.type_code()),
        }
    }
}

impl PartialOrd for Column {
    fn partial_cmp(&self, other: &Column) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Hash for Column {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.type_code().hash(state);
        match self {
            Column::Bool(v) => v.hash(state),
            Column::Long(v) => v.hash(state),
            Column::Float(v) => {
                v.len().hash(state);
                for x in v {
                    hash_float(*x, state);
                }
            }
            Column::Char(v) => v.hash(state),
            Column::Sym(v) => v.hash(state),
        }
    }
}

impl Column {
    /// `0 1 .. n-1`.
    pub fn range(n: usize) -> Column {
        Column::Long((0i64..).take(n).collect())
    }

    /// q list type code (positive).
    pub fn type_code(&self) -> i8 {
        match self {
            Column::Bool(_) => 1,
            Column::Long(_) => 7,
            Column::Float(_) => 9,
            Column::Char(_) => 10,
            Column::Sym(_) => 11,
        }
    }

    pub fn len(&self) -> usize {
        match self {
            Column::Bool(v) => v.len(),
            Column::Long(v) => v.len(),
            Column::Float(v) => v.len(),
            Column::Char(v) => v.len(),
            Column::Sym(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The null of this column's element type. q has no boolean null, so
    /// `Bool` yields `0b`.
    pub fn null_atom(&self) -> Atom {
        match self {
            Column::Bool(_) => Atom::Boolean(false),
            Column::Long(_) => Atom::Integer(i64::MIN),
            Column::Float(_) => Atom::Float(f64::NAN),
            Column::Char(_) => Atom::Character(' '),
            Column::Sym(_) => Atom::Symbol(Sym::NULL),
        }
    }

    /// Element `i` as an atom; out of range gives the typed null.
    pub fn get(&self, i: usize) -> Atom {
        match self {
            Column::Bool(v) => v.get(i).map(|&x| Atom::Boolean(x)),
            Column::Long(v) => v.get(i).map(|&x| Atom::Integer(x)),
            Column::Float(v) => v.get(i).map(|&x| Atom::Float(x)),
            Column::Char(v) => v.get(i).map(|&x| Atom::Character(x)),
            Column::Sym(v) => v.get(i).map(|&x| Atom::Symbol(x)),
        }
        .unwrap_or_else(|| self.null_atom())
    }

    /// Every element as a boxed atom value.
    pub fn atoms(&self) -> Vec<Value> {
        (0..self.len()).map(|i| Value::Atom(self.get(i))).collect()
    }

    /// Typed gather: element `idx[k]` for each `k`. Negative and out-of-range
    /// indices give the typed null; an empty `idx` gives an empty column of
    /// the same type.
    pub fn index(&self, idx: &[i64]) -> Column {
        fn gather<T: Copy>(v: &[T], idx: &[i64], null: T) -> Vec<T> {
            idx.iter()
                .map(|&i| {
                    usize::try_from(i)
                        .ok()
                        .and_then(|i| v.get(i))
                        .copied()
                        .unwrap_or(null)
                })
                .collect()
        }
        match self {
            Column::Bool(v) => Column::Bool(gather(v, idx, false)),
            Column::Long(v) => Column::Long(gather(v, idx, i64::MIN)),
            Column::Float(v) => Column::Float(gather(v, idx, f64::NAN)),
            Column::Char(v) => Column::Char(gather(v, idx, ' ')),
            Column::Sym(v) => Column::Sym(gather(v, idx, Sym::NULL)),
        }
    }

    /// The elements at `idx`, each in range, in that order.
    #[must_use]
    pub fn permute(&self, idx: &[usize]) -> Column {
        fn pick<T: Copy>(v: &[T], idx: &[usize]) -> Vec<T> {
            idx.iter().map(|&i| v[i]).collect()
        }
        match self {
            Column::Bool(v) => Column::Bool(pick(v, idx)),
            Column::Long(v) => Column::Long(pick(v, idx)),
            Column::Float(v) => Column::Float(pick(v, idx)),
            Column::Char(v) => Column::Char(pick(v, idx)),
            Column::Sym(v) => Column::Sym(pick(v, idx)),
        }
    }

    /// The elements whose slot in `mask` equals `wanted`, in order.
    #[must_use]
    pub fn filter_mask(&self, mask: &[bool], wanted: bool) -> Column {
        fn pick<T: Copy>(v: &[T], mask: &[bool], wanted: bool) -> Vec<T> {
            let count = mask.iter().take(v.len()).filter(|&&m| m == wanted).count();
            let mut out = Vec::with_capacity(count);
            for (&x, &m) in v.iter().zip(mask) {
                if m == wanted {
                    out.push(x);
                }
            }
            out
        }
        match self {
            Column::Bool(v) => Column::Bool(pick(v, mask, wanted)),
            Column::Long(v) => Column::Long(pick(v, mask, wanted)),
            Column::Float(v) => Column::Float(pick(v, mask, wanted)),
            Column::Char(v) => Column::Char(pick(v, mask, wanted)),
            Column::Sym(v) => Column::Sym(pick(v, mask, wanted)),
        }
    }

    /// The elements `from..to`, copied as they lie.
    #[must_use]
    pub fn slice(&self, from: usize, to: usize) -> Column {
        match self {
            Column::Bool(v) => Column::Bool(v[from..to].to_vec()),
            Column::Long(v) => Column::Long(v[from..to].to_vec()),
            Column::Float(v) => Column::Float(v[from..to].to_vec()),
            Column::Char(v) => Column::Char(v[from..to].to_vec()),
            Column::Sym(v) => Column::Sym(v[from..to].to_vec()),
        }
    }

    /// All elements but the one at `at`, which must be in range.
    #[must_use]
    pub fn without(&self, at: usize) -> Column {
        fn skip<T: Copy>(v: &[T], at: usize) -> Vec<T> {
            [&v[..at], &v[at + 1..]].concat()
        }
        match self {
            Column::Bool(v) => Column::Bool(skip(v, at)),
            Column::Long(v) => Column::Long(skip(v, at)),
            Column::Float(v) => Column::Float(skip(v, at)),
            Column::Char(v) => Column::Char(skip(v, at)),
            Column::Sym(v) => Column::Sym(skip(v, at)),
        }
    }

    /// Amend: element `pos[k]` becomes `src[k]` (a one-element `src` is broadcast), so with a
    /// duplicate position the last one wins. `'type` unless `src` has this column's type, in
    /// which case nothing is changed. The caller has checked that every position is in range
    /// and that `src` has one element or `pos.len()`.
    pub fn assign(&mut self, pos: &[usize], src: &Column) -> QResult<()> {
        fn put<T: Copy>(dst: &mut [T], pos: &[usize], src: &[T]) {
            if let [x] = src {
                pos.iter().for_each(|&p| dst[p] = *x);
            } else {
                pos.iter().zip(src).for_each(|(&p, x)| dst[p] = *x);
            }
        }
        match (self, src) {
            (Column::Bool(d), Column::Bool(s)) => put(d, pos, s),
            (Column::Long(d), Column::Long(s)) => put(d, pos, s),
            (Column::Float(d), Column::Float(s)) => put(d, pos, s),
            (Column::Char(d), Column::Char(s)) => put(d, pos, s),
            (Column::Sym(d), Column::Sym(s)) => put(d, pos, s),
            _ => return Err(QError::Type),
        }
        Ok(())
    }

    /// q `#`: the first `n` elements, wrapping cyclically past the end; a
    /// negative `n` takes `-n` elements ending at the last one, also wrapping.
    /// Taking from an empty column gives `|n|` typed nulls. `'domain` when
    /// `|n|` exceeds `MAX_ELEMS`.
    pub fn take(&self, n: i64) -> QResult<Column> {
        let count = checked_len(n.checked_abs().ok_or(QError::Domain)?)?;
        let len = self.len();
        let start = if n < 0 && len > 0 {
            (len - count % len) % len
        } else {
            0
        };
        if len > 0 && count <= len {
            return Ok(self.slice(start, start + count));
        }
        // an empty column repeats its null
        fn repeat<T: Copy>(v: &[T], null: T, start: usize, count: usize) -> Vec<T> {
            if v.is_empty() {
                return vec![null; count];
            }
            v.iter().copied().cycle().skip(start).take(count).collect()
        }
        Ok(match self {
            Column::Bool(v) => Column::Bool(repeat(v, false, start, count)),
            Column::Long(v) => Column::Long(repeat(v, i64::MIN, start, count)),
            Column::Float(v) => Column::Float(repeat(v, f64::NAN, start, count)),
            Column::Char(v) => Column::Char(repeat(v, ' ', start, count)),
            Column::Sym(v) => Column::Sym(repeat(v, Sym::NULL, start, count)),
        })
    }

    /// Join two columns of the same type; `None` when the types differ so the
    /// caller can fall back to a general list.
    pub fn concat(&self, other: &Column) -> Option<Column> {
        fn join<T: Clone>(a: &[T], b: &[T]) -> Vec<T> {
            [a, b].concat()
        }
        Some(match (self, other) {
            (Column::Bool(a), Column::Bool(b)) => Column::Bool(join(a, b)),
            (Column::Long(a), Column::Long(b)) => Column::Long(join(a, b)),
            (Column::Float(a), Column::Float(b)) => Column::Float(join(a, b)),
            (Column::Char(a), Column::Char(b)) => Column::Char(join(a, b)),
            (Column::Sym(a), Column::Sym(b)) => Column::Sym(join(a, b)),
            _ => return None,
        })
    }

    /// Collapse same-typed atoms into a column. `None` for an empty slice (no
    /// type to infer), mixed types (no int to float promotion; that is the
    /// literal parser's job) and atom types without a column (temporals).
    pub fn from_atoms(atoms: &[Atom]) -> Option<Column> {
        fn all<T>(atoms: &[Atom], f: impl Fn(&Atom) -> Option<T>) -> Option<Vec<T>> {
            atoms.iter().map(f).collect()
        }
        Some(match atoms.first()? {
            Atom::Boolean(_) => Column::Bool(all(atoms, |a| match a {
                Atom::Boolean(b) => Some(*b),
                _ => None,
            })?),
            Atom::Integer(_) => Column::Long(all(atoms, |a| match a {
                Atom::Integer(i) => Some(*i),
                _ => None,
            })?),
            Atom::Float(_) => Column::Float(all(atoms, |a| match a {
                Atom::Float(x) => Some(*x),
                _ => None,
            })?),
            Atom::Character(_) => Column::Char(all(atoms, |a| match a {
                Atom::Character(c) => Some(*c),
                _ => None,
            })?),
            Atom::Symbol(_) => Column::Sym(all(atoms, |a| match a {
                Atom::Symbol(s) => Some(*s),
                _ => None,
            })?),
            _ => return None,
        })
    }
}
