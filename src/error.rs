use std::fmt::Display;

use owo_colors::OwoColorize;
use pest::error::LineColLocation;
use thiserror::Error;

use crate::{
    ast::{ExprType, Span, Spannable, SpannedName},
    parser::Rule,
};

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub struct Error {
    variant: ErrorVariant,
    hints: Vec<Self>,
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
enum ErrorVariant {
    Spanned(Box<pest::error::Error<Rule>>),
    Unspanned(String),
}

impl Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.variant)?;
        for hint in &self.hints {
            writeln!(f)?;
            writeln!(f)?;
            write!(f, "{}: {}", "hint".blue().bold(), hint.variant)?;
        }
        Ok(())
    }
}

impl Display for ErrorVariant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spanned(error) => write!(f, "{error}"),
            Self::Unspanned(msg) => write!(f, "{msg}"),
        }
    }
}

impl From<pest::error::Error<Rule>> for Error {
    fn from(value: pest::error::Error<Rule>) -> Self {
        Self {
            variant: ErrorVariant::Spanned(Box::new(value)),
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

    pub fn new_unspanned(message: impl Into<String>) -> Self {
        Self {
            variant: ErrorVariant::Unspanned(message.into()),
            hints: vec![],
        }
    }

    pub fn unbound_variable(name: SpannedName<'_>) -> Self {
        Self::new(format!("unbound variable `{name}`"), name.span())
    }

    pub fn wrong_type(expected: &ExprType, actual: &ExprType, span: Span<'_>) -> Self {
        Self::new(
            format!(
                "expression was expected to have type `{expected}`, but has type `{actual}` instead"
            ),
            span,
        )
    }

    pub fn group(mut self, hint: Self) -> Self {
        self.hints.push(hint);
        self
    }

    pub fn location(&self) -> Option<LineColLocation> {
        match &self.variant {
            ErrorVariant::Spanned(error) => Some(error.line_col.clone()),
            ErrorVariant::Unspanned(_) => None,
        }
    }

    pub fn message(&self) -> String {
        match &self.variant {
            ErrorVariant::Spanned(error) => error.variant.message().to_string(),
            ErrorVariant::Unspanned(message) => message.clone(),
        }
    }

    pub fn hint(self, message: impl Into<String>, span: Span<'_>) -> Self {
        self.group(Error::new(message, span))
    }

    pub fn hint_unspanned(self, message: impl Into<String>) -> Self {
        self.group(Error::new_unspanned(message))
    }

    pub fn hints(&self) -> &[Self] {
        &self.hints
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub struct Warnings(Vec<Error>);

impl Default for Warnings {
    fn default() -> Self {
        Self::new()
    }
}

impl Warnings {
    pub fn new() -> Self {
        Self(vec![])
    }

    pub fn emit(mut self, message: impl Into<String>, span: Span<'_>) -> Self {
        self.0.push(Error::new(message, span));
        self
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
impl IntoIterator for Warnings {
    type IntoIter = std::vec::IntoIter<Error>;
    type Item = Error;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
