//! q-style errors: a quote followed by a short name (`'type`), with a detail
//! where the name alone would lose information.

/// An error raised while lexing, parsing or evaluating O code.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QError {
    #[error("'type")]
    Type,
    #[error("'length")]
    Length,
    #[error("'rank")]
    Rank,
    /// An implementation limit (q's `'limit`), e.g. value nesting deeper than
    /// `MAX_VALUE_DEPTH`.
    #[error("'limit: {0}")]
    Limit(String),
    #[error("'domain")]
    Domain,
    #[error("'nyi: {0}")]
    Nyi(String),
    #[error("'parse: {0}")]
    Parse(String),
    #[error("'{0} (Undefined variable)")]
    Undefined(String),
    #[error("'stack")]
    Stack,
    #[error("'overflow")]
    Overflow,
    #[error("'{0}")]
    Signal(String),
}

pub type QResult<T> = Result<T, QError>;

impl QError {
    pub fn parse(detail: impl Into<String>) -> Self {
        QError::Parse(detail.into())
    }

    /// The `'limit` for a value holding more than `max` items.
    pub fn too_many_items(max: usize) -> Self {
        QError::Limit(format!("value larger than {max} items"))
    }
}
