use std::fmt::Display;

use owo_colors::OwoColorize;
use thiserror::Error;

use crate::{ast::{ExprType, Span, SpannedIdent}, parser::Rule};

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub struct Error {
    variant: ErrorVariant,
    hints: Vec<Error>,
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
enum ErrorVariant {
    Spanned(Box<pest::error::Error<Rule>>),
    Unspanned(String),
}

impl Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", "error".red().bold(), self.variant)?;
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

    pub fn unbound_variable(name: &SpannedIdent<'_>) -> Self {
        let ident = name.ident();
        Self::new(format!("unbound variable `{ident}`"), name.span())
    }

    pub fn wrong_type(expected: &ExprType, actual: &ExprType, span: Span<'_>) -> Self {
        Self::new(
            format!(
                "expression was expected to have type `{expected}`, but has type `{actual}` instead"
            ),
            span,
        )
    }

    pub fn hint(mut self, message: impl Into<String>, span: Span<'_>) -> Self {
        self.hints.push(Error::new(message, span));
        self
    }

    pub fn hint_unspanned(mut self, message: impl Into<String>) -> Self {
        self.hints.push(Error::new_unspanned(message));
        self
    }
}

pub type Result<T> = std::result::Result<T, Error>;
