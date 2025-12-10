use pest::Span;
use thiserror::Error;

use crate::{parser::Rule, tast::ExprType};

#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[error("{source}")]
pub struct Error {
    source: Box<pest::error::Error<Rule>>,
    hints: Vec<Error>,
}

impl From<pest::error::Error<Rule>> for Error {
    fn from(value: pest::error::Error<Rule>) -> Self {
        Self {
            source: Box::new(value),
            hints: vec![],
        }
    }
}

impl Error {
    pub fn new(message: impl Into<String>, span: Span<'_>) -> Self {
        let message = message.into();
        Self::from(pest::error::Error::new_from_span(
            pest::error::ErrorVariant::CustomError { message },
            span,
        ))
    }

    pub fn wrong_type(expected: &ExprType, actual: &ExprType, span: Span<'_>) -> Self {
        Self::new(
            format!(
                "expression was expected to have type {expected}, but has type {actual} instead"
            ),
            span,
        )
    }

    pub fn hint(mut self, hint: Self) -> Self {
        self.hints.push(hint);
        self
    }
}

pub type Result<T> = std::result::Result<T, Error>;
