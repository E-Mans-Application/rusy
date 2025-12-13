use std::{fmt::Display, sync::Arc};

use derive_more::{AsRef, Deref, From, Into};
use derive_where::derive_where;
use pest::Span;

#[derive(Clone, Copy, Debug)]
#[derive_where(PartialEq, Eq, Hash; T)]
pub struct Spanned<'i, T> {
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
pub struct Ident(#[deref(forward)] Arc<str>);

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

#[derive(Clone, Debug, PartialEq)]
pub enum ExprVariant<'i> {
    Lit(Literal),
    Ident(SpannedIdent<'i>),
    FunApp(SpannedIdent<'i>, Vec<Expr<'i>>),
    IfThenElse(Box<Expr<'i>>, Box<Expr<'i>>, Box<Expr<'i>>),
    UnOp(Spanned<'i, UnOp>, Box<Expr<'i>>),
    BinOp(Spanned<'i, BinOp>, Box<Expr<'i>>, Box<Expr<'i>>),
    Tuple(Vec<Expr<'i>>),
}

impl<'i> ExprVariant<'i> {
    pub fn un_op(op: Spanned<'i, UnOp>, expr: Expr<'i>) -> Self {
        Self::UnOp(op, Box::new(expr))
    }
    pub fn bin_op(op: Spanned<'i, BinOp>, lhs: Expr<'i>, rhs: Expr<'i>) -> Self {
        Self::BinOp(op, Box::new(lhs), Box::new(rhs))
    }
    pub fn if_then_else(cond: Expr<'i>, if_true: Expr<'i>, if_false: Expr<'i>) -> Self {
        Self::IfThenElse(Box::new(cond), Box::new(if_true), Box::new(if_false))
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct Expr<'i> {
    variant: ExprVariant<'i>,
    #[derive_where(skip)]
    span: Span<'i>,
}

impl<'i> Expr<'i> {
    pub fn new(expr: ExprVariant<'i>, span: Span<'i>) -> Self {
        Self {
            variant: expr,
            span,
        }
    }

    pub fn variant(&self) -> &ExprVariant<'i> {
        &self.variant
    }

    pub fn span(&self) -> Span<'i> {
        self.span
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(ExprVariant<'i>, Span<'i>) -> U,
    {
        f(self.variant, self.span)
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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Var<'i> {
    name: SpannedIdent<'i>,
    typ: VarType,
}

impl<'i> Var<'i> {
    pub fn new(name: SpannedIdent<'i>, typ: VarType) -> Self {
        Self { name, typ }
    }

    pub fn spanned_name(&self) -> &SpannedIdent<'i> {
        &self.name
    }

    pub fn name(&self) -> &Ident {
        self.name.ident()
    }

    pub fn span(&self) -> Span<'i> {
        self.name.span()
    }

    pub fn typ(&self) -> VarType {
        self.typ
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct Equation<'i> {
    lvalues: Vec<SpannedIdent<'i>>,
    expr: Expr<'i>,
    #[derive_where(skip)]
    span: Span<'i>,
}

impl<'i> Equation<'i> {
    pub fn new(lvalues: Vec<SpannedIdent<'i>>, expr: Expr<'i>, span: Span<'i>) -> Self {
        Self {
            lvalues,
            expr,
            span,
        }
    }

    pub fn lvalues(&self) -> &[SpannedIdent<'i>] {
        &self.lvalues
    }

    pub fn expr(&self) -> &Expr<'i> {
        &self.expr
    }

    pub fn span(&self) -> Span<'i> {
        self.span
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(Vec<SpannedIdent<'i>>, Expr<'i>, Span<'i>) -> U,
    {
        f(self.lvalues, self.expr, self.span)
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct ResetBlock<'i> {
    body: Vec<NodeItem<'i>>,
    every: Expr<'i>,
    #[derive_where(skip)]
    span: Span<'i>,
}

impl<'i> ResetBlock<'i> {
    pub fn new(body: Vec<NodeItem<'i>>, every: Expr<'i>, span: Span<'i>) -> Self {
        Self { body, every, span }
    }

    pub fn span(&self) -> Span<'i> {
        self.span
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(Vec<NodeItem<'i>>, Expr<'i>, Span<'i>) -> U,
    {
        f(self.body, self.every, self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeSignature<'i> {
    name: SpannedIdent<'i>,
    params: Arc<[Var<'i>]>,
    returns: Arc<[Var<'i>]>,
}

impl<'i> NodeSignature<'i> {
    pub fn new(name: SpannedIdent<'i>, params: Arc<[Var<'i>]>, returns: Arc<[Var<'i>]>) -> Self {
        Self {
            name,
            params,
            returns,
        }
    }

    pub fn spanned_name(&self) -> &SpannedIdent<'i> {
        &self.name
    }

    pub fn name(&self) -> &Ident {
        self.name.ident()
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

#[derive(Clone, Debug, PartialEq)]
pub enum NodeItem<'i> {
    Equation(Equation<'i>),
    ResetBlock(ResetBlock<'i>),
}

impl<'i> NodeItem<'i> {
    pub fn span(&self) -> Span<'i> {
        match self {
            Self::Equation(eq) => eq.span(),
            Self::ResetBlock(block) => block.span(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node<'i> {
    signature: NodeSignature<'i>,
    local_vars: Vec<Var<'i>>,
    body: Vec<NodeItem<'i>>,
}

impl<'i> Node<'i> {
    pub fn new(
        signature: NodeSignature<'i>,
        local_vars: Vec<Var<'i>>,
        body: Vec<NodeItem<'i>>,
    ) -> Self {
        Self {
            signature,
            local_vars,
            body,
        }
    }

    pub fn name(&self) -> &Ident {
        self.signature.name()
    }

    pub fn signature(&self) -> &NodeSignature<'i> {
        &self.signature
    }

    pub fn input_args(&self) -> &[Var<'i>] {
        self.signature.input_args()
    }
    pub fn output_args(&self) -> &[Var<'i>] {
        self.signature.output_args()
    }
    pub fn local_vars(&self) -> &[Var<'i>] {
        &self.local_vars
    }

    pub fn body(&self) -> &[NodeItem<'i>] {
        &self.body
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(NodeSignature<'i>, Vec<Var<'i>>, Vec<NodeItem<'i>>) -> U,
    {
        f(self.signature, self.local_vars, self.body)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FileAst<'i> {
    nodes: Vec<Node<'i>>,
}

impl<'i> FileAst<'i> {
    pub fn new(nodes: Vec<Node<'i>>) -> Self {
        Self { nodes }
    }

    pub fn nodes(&self) -> &[Node<'i>] {
        &self.nodes
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(Vec<Node<'i>>) -> U,
    {
        f(self.nodes)
    }
}

pub fn merge_spans<'i>(lhs: Span<'i>, rhs: Span<'i>) -> Option<Span<'i>> {
    let input = lhs.get_input();
    (input.as_ptr() == rhs.get_input().as_ptr())
        .then(|| Span::new(input, lhs.start(), rhs.end()))
        .flatten()
}
