use derive_where::derive_where;

use crate::ast::{BinOp, Ident, Literal, NodeSignature, Span, Spanned, SpannedIdent, UnOp, Var};

#[derive(Clone, Debug, PartialEq)]
pub enum ExprVariant<'i> {
    Lit(Literal),
    Ident(SpannedIdent<'i>),
    FunApp(SpannedIdent<'i>, Vec<Expr<'i>>),
    IfThenElse(Box<Expr<'i>>, Box<Expr<'i>>, Box<Expr<'i>>),
    When(bool, SpannedIdent<'i>, Box<Expr<'i>>),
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
    pub fn when(value: bool, clock: SpannedIdent<'i>, expr: Expr<'i>) -> Self {
        Self::When(value, clock, Box::new(expr))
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

    pub fn body(&self) -> &[NodeItem<'i>] {
        &self.body
    }

    pub fn reset_condition(&self) -> &Expr<'i> {
        &self.every
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(Vec<NodeItem<'i>>, Expr<'i>, Span<'i>) -> U,
    {
        f(self.body, self.every, self.span)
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
