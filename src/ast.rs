use std::{fmt::Display, sync::Arc};

use derive_more::AsRef;
use derive_where::derive_where;
use pest::Span;

use crate::tast::ExprType;

pub type Ident = Arc<str>;

#[derive(Clone, Debug, AsRef)]
#[derive_where(PartialEq, Eq, Hash)]
pub struct SpannedIdent<'a> {
    #[as_ref]
    ident: Ident,
    #[derive_where(skip)]
    span: Span<'a>,
}

impl<'a> SpannedIdent<'a> {
    pub fn new(ident: Ident, span: Span<'a>) -> Self {
        Self { ident, span }
    }

    pub fn span(&self) -> Span<'a> {
        self.span
    }

    pub fn ident(&self) -> &Ident {
        self.as_ref()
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
    LitInt(u64),
    LitFloat(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprVariant<'a> {
    Lit(Literal),
    Ident(Ident),
    FunApp(Ident, Vec<Expr<'a>>),
    IfThenElse(Box<Expr<'a>>, Box<Expr<'a>>, Box<Expr<'a>>),
    UnOp(UnOp, Box<Expr<'a>>),
    BinOp(BinOp, Box<Expr<'a>>, Box<Expr<'a>>),
    Tuple(Vec<Expr<'a>>),
}

impl<'a> ExprVariant<'a> {
    pub fn un_op(op: UnOp, expr: Expr<'a>) -> Self {
        Self::UnOp(op, Box::new(expr))
    }
    pub fn bin_op(op: BinOp, lhs: Expr<'a>, rhs: Expr<'a>) -> Self {
        Self::BinOp(op, Box::new(lhs), Box::new(rhs))
    }
    pub fn if_then_else(cond: Expr<'a>, if_true: Expr<'a>, if_false: Expr<'a>) -> Self {
        Self::IfThenElse(Box::new(cond), Box::new(if_true), Box::new(if_false))
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct Expr<'a> {
    variant: ExprVariant<'a>,
    #[derive_where(skip)]
    span: Span<'a>,
}

impl<'a> Expr<'a> {
    pub fn new(expr: ExprVariant<'a>, span: Span<'a>) -> Self {
        Self {
            variant: expr,
            span,
        }
    }

    pub fn into_raw_parts(self) -> (ExprVariant<'a>, Span<'a>) {
        (self.variant, self.span)
    }

    pub fn variant(&self) -> &ExprVariant<'a> {
        &self.variant
    }

    pub fn span(&self) -> Span<'a> {
        self.span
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
pub struct Var<'a> {
    name: SpannedIdent<'a>,
    typ: VarType,
}

impl<'a> Var<'a> {
    pub fn new(name: SpannedIdent<'a>, typ: VarType) -> Self {
        Self { name, typ }
    }

    pub fn name(&self) -> &SpannedIdent<'a> {
        &self.name
    }

    pub fn typ(&self) -> VarType {
        self.typ
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct Equation<'a> {
    lvalues: Vec<Ident>,
    expr: Expr<'a>,
    #[derive_where(skip)]
    span: Span<'a>,
}

impl<'a> Equation<'a> {
    pub fn new(lvalues: Vec<Ident>, expr: Expr<'a>, span: Span<'a>) -> Self {
        Self {
            lvalues,
            expr,
            span,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeSignature<'a> {
    name: SpannedIdent<'a>,
    params: Vec<Var<'a>>,
    returns: Vec<Var<'a>>,
}

impl<'a> NodeSignature<'a> {
    pub fn new(name: SpannedIdent<'a>, params: Vec<Var<'a>>, returns: Vec<Var<'a>>) -> Self {
        Self {
            name,
            params,
            returns,
        }
    }

    pub fn name(&self) -> &SpannedIdent<'a> {
        &self.name
    }

    pub fn input_args(&self) -> &[Var<'a>] {
        &self.params
    }

    pub fn input_types(&self) -> Vec<VarType> {
        self.params.iter().map(|var| var.typ()).collect()
    }

    pub fn output_args(&self) -> &[Var<'a>] {
        &self.returns
    }

    pub fn output_type(&self) -> ExprType {
        self.returns.iter().map(|var| var.typ()).collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node<'a> {
    signature: NodeSignature<'a>,
    local_vars: Vec<Var<'a>>,
    equations: Vec<Equation<'a>>,
}

impl<'a> Node<'a> {
    pub fn new(
        signature: NodeSignature<'a>,
        local_vars: Vec<Var<'a>>,
        equations: Vec<Equation<'a>>,
    ) -> Self {
        Self {
            signature,
            local_vars,
            equations,
        }
    }
}

#[derive(Clone, Debug)]
pub struct File<'a> {
    nodes: Vec<Node<'a>>,
}

impl<'a> File<'a> {
    pub fn new(nodes: Vec<Node<'a>>) -> Self {
        Self { nodes }
    }
}
