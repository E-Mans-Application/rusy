mod clock;
mod typed;
mod untyped;

pub use clock::*;
pub use typed::*;
pub use untyped::*;

use std::{fmt::Display, rc::Rc};

use derive_more::{AsRef, Deref, From, Into};
use derive_where::derive_where;
pub use pest::Span;

#[derive(Clone, Copy, Debug, AsRef, Deref)]
#[derive_where(PartialEq, Eq, Hash; T)]
pub struct Spanned<'i, T> {
    #[deref]
    #[as_ref]
    value: T,
    #[derive_where(skip)]
    span: Span<'i>,
}

impl<'i, T> Spanned<'i, T> {
    pub fn new(value: T, span: Span<'i>) -> Self {
        Self { value, span }
    }

    pub fn value(&self) -> &T {
        &self.value
    }

    pub fn into_value(self) -> T {
        self.value
    }

    pub fn span(&self) -> Span<'i> {
        self.span
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, From, Into, AsRef, Deref)]
pub struct Ident(#[deref(forward)] Rc<str>);

impl From<&str> for Ident {
    fn from(value: &str) -> Self {
        Self(value.into())
    }
}

pub type SpannedIdent<'i> = Spanned<'i, Ident>;

impl<'i> SpannedIdent<'i> {
    pub fn ident(&self) -> &Ident {
        self.value()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinOp {
    Plus,
    Minus,
    Mul,
    Div,
    Gt,
    Ge,
    Lt,
    Le,
    Eq,
    Neq,
    And,
    Or,
    Mod,
    Arrow,
    Impl,
    Fby,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnOp {
    Minus,
    Not,
    Pre,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Literal {
    LitBool(bool),
    LitInt(i64),
    LitFloat(f64),
}

impl PartialOrd for Literal {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        match (self, other) {
            (Self::LitInt(lhs), Self::LitInt(rhs)) => Some(lhs.cmp(rhs)),
            (Self::LitFloat(lhs), Self::LitFloat(rhs)) => lhs.partial_cmp(rhs),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VarType {
    Int,
    Float,
    Bool,
}

impl Display for VarType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Int => write!(f, "int"),
            Self::Float => write!(f, "real"),
            Self::Bool => write!(f, "bool"),
        }
    }
}

pub fn merge_spans<'i>(lhs: Span<'i>, rhs: Span<'i>) -> Option<Span<'i>> {
    let input = lhs.get_input();
    (input.as_ptr() == rhs.get_input().as_ptr())
        .then(|| Span::new(input, lhs.start(), rhs.end()))
        .flatten()
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Var<'i> {
    name: SpannedIdent<'i>,
    typ: VarType,
    clock: Clock<'i>,
}

impl<'i> Var<'i> {
    pub fn new(name: SpannedIdent<'i>, typ: VarType, clock: Clock<'i>) -> Self {
        Self { name, typ, clock }
    }

    pub fn name(&self) -> &SpannedIdent<'i> {
        &self.name
    }

    pub fn span(&self) -> Span<'i> {
        self.name.span()
    }

    pub fn typ(&self) -> VarType {
        self.typ
    }

    pub fn clock(&self) -> &Clock<'i> {
        &self.clock
    }

    pub fn clock_mut(&mut self) -> &mut Clock<'i> {
        &mut self.clock
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(SpannedIdent<'i>, VarType, Clock<'i>) -> U,
    {
        f(self.name, self.typ, self.clock)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeSignature<'i> {
    name: SpannedIdent<'i>,
    params: Vec<Var<'i>>,
    returns: Vec<Var<'i>>,
}

impl<'i> NodeSignature<'i> {
    pub fn new(name: SpannedIdent<'i>, params: Vec<Var<'i>>, returns: Vec<Var<'i>>) -> Self {
        Self {
            name,
            params,
            returns,
        }
    }

    pub fn name(&self) -> &SpannedIdent<'i> {
        &self.name
    }

    pub fn span(&self) -> Span<'i> {
        self.name.span()
    }

    pub fn input_args(&self) -> &[Var<'i>] {
        &self.params
    }

    pub fn input_types(&self) -> Vec<VarType> {
        self.params.iter().map(|var| var.typ()).collect()
    }

    pub fn output_args(&self) -> &[Var<'i>] {
        &self.returns
    }

    pub fn output_types(&self) -> Vec<VarType> {
        self.returns.iter().map(|var| var.typ()).collect()
    }
}
