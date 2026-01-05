pub mod atomic;
mod body;
mod clock;
mod ident;
pub mod imperative;
mod signature;
mod typed;

use std::borrow::Borrow;

pub use body::*;
pub use clock::*;
pub use ident::*;
pub use signature::*;
pub use typed::*;

use derive_more::{AsRef, Deref};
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

impl<T> Borrow<T> for Spanned<'_, T> {
    fn borrow(&self) -> &T {
        self
    }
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

    pub fn map<F, U>(self, f: F) -> Spanned<'i, U>
    where
        F: FnOnce(T) -> U,
    {
        Spanned::new(f(self.value), self.span)
    }
}

pub trait Spannable<'i> {
    fn span(&self) -> Span<'i>;
}

impl<'i, T> Spannable<'i> for Spanned<'i, T> {
    fn span(&self) -> Span<'i> {
        self.span
    }
}

/// A node variable of which the clock annotation was not expanded yet.
/// 
/// See also [`Arg`] for the type that appears in public node signature.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Var<'i> {
    name: SpannedName<'i>,
    typ: VarType,
    clock: Option<ClockAnnotation<'i>>,
}

impl<'i> Var<'i> {
    pub fn new(name: SpannedName<'i>, typ: VarType, clock: Option<ClockAnnotation<'i>>) -> Self {
        Self { name, typ, clock }
    }

    pub fn name(&self) -> SpannedName<'i> {
        self.name
    }

    pub fn typ(&self) -> VarType {
        self.typ
    }

    pub fn with_clock(&self, clock: Clock) -> ClockedVar<'i> {
        ClockedVar::new(self.name(), self.typ(), clock)
    }

    pub fn clock_annotation(&self) -> Option<ClockAnnotation<'i>> {
        self.clock
    }
}

impl<'i> Spannable<'i> for Var<'i> {
    fn span(&self) -> Span<'i> {
        self.name.span()
    }
}

/// A node variable with resolved clock annotation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ClockedVar<'i> {
    name: SpannedName<'i>,
    typ: VarType,
    clock: Clock,
}

impl<'i> ClockedVar<'i> {
    pub fn new(name: SpannedName<'i>, typ: VarType, clock: Clock) -> Self {
        Self { name, typ, clock }
    }

    pub fn name(&self) -> SpannedName<'i> {
        self.name
    }

    pub fn typ(&self) -> VarType {
        self.typ
    }

    pub fn clock(&self) -> &Clock {
        &self.clock
    }
}

impl<'i> Spannable<'i> for ClockedVar<'i> {
    fn span(&self) -> Span<'i> {
        self.name.span()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node<'i, Var, Expr> {
    name: SpannedName<'i>,
    input_args: Vec<Var>,
    output_args: Vec<Var>,
    local_vars: Vec<Var>,
    body: Vec<NodeItem<'i, Expr>>,
}

impl<'i, Var, Expr> Node<'i, Var, Expr> {
    pub fn new(
        name: SpannedName<'i>,
        input_args: Vec<Var>,
        output_args: Vec<Var>,
        local_vars: Vec<Var>,
        body: Vec<NodeItem<'i, Expr>>,
    ) -> Self {
        Self {
            name,
            input_args,
            output_args,
            local_vars,
            body,
        }
    }

    pub fn name(&self) -> SpannedName<'i> {
        self.name
    }

    pub fn span(&self) -> Span<'i> {
        self.name.span()
    }

    pub fn input_args(&self) -> &[Var] {
        &self.input_args
    }
    pub fn output_args(&self) -> &[Var] {
        &self.output_args
    }
    pub fn local_vars(&self) -> &[Var] {
        &self.local_vars
    }

    pub fn body(&self) -> &[NodeItem<'i, Expr>] {
        &self.body
    }
}

impl<'i, Var, Expr> Node<'i, Var, Expr>
where
    for<'a> &'a Var: Into<Arg<'i>>,
{
    pub fn make_signature(&self) -> NodeSignature<'i> {
        let params = self.input_args.iter().map(Into::into).collect();
        let returns = self.output_args.iter().map(Into::into).collect();
        NodeSignature::new(self.name, params, returns)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FileAst<Node> {
    nodes: Vec<Node>,
}

impl<Node> FileAst<Node> {
    pub fn new(nodes: Vec<Node>) -> Self {
        Self { nodes }
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }
}
