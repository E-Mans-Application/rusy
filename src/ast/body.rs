use std::fmt::Display;

use derive_where::derive_where;

use crate::{
    Result,
    ast::{Span, Spannable, Spanned, SpannedName},
};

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
    PrimCast(VarType),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Literal {
    LitBool(bool),
    LitInt(i64),
    LitFloat(f64),
}

impl Literal {
    pub fn typ(self) -> VarType {
        match self {
            Self::LitBool(_) => VarType::Bool,
            Self::LitInt(_) => VarType::Int,
            Self::LitFloat(_) => VarType::Float,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind<'i, Expr> {
    Lit(Literal),
    Ident(SpannedName<'i>),
    NodeApp(SpannedName<'i>, Vec<Expr>),
    IfThenElse(Box<Expr>, Box<Expr>, Box<Expr>),
    When(bool, SpannedName<'i>, Box<Expr>),
    Merge(SpannedName<'i>, Box<Expr>, Box<Expr>),
    UnOp(Spanned<'i, UnOp>, Box<Expr>),
    BinOp(Spanned<'i, BinOp>, Box<Expr>, Box<Expr>),
    Tuple(Vec<Expr>),
}

impl<'i, Expr> ExprKind<'i, Expr> {
    pub fn un_op(op: Spanned<'i, UnOp>, expr: Expr) -> Self {
        Self::UnOp(op, Box::new(expr))
    }
    pub fn bin_op(op: Spanned<'i, BinOp>, lhs: Expr, rhs: Expr) -> Self {
        Self::BinOp(op, Box::new(lhs), Box::new(rhs))
    }
    pub fn if_then_else(cond: Expr, if_true: Expr, if_false: Expr) -> Self {
        Self::IfThenElse(Box::new(cond), Box::new(if_true), Box::new(if_false))
    }
    pub fn when(value: bool, clock: SpannedName<'i>, expr: Expr) -> Self {
        Self::When(value, clock, Box::new(expr))
    }
    pub fn merge(clock: SpannedName<'i>, if_true: Expr, if_false: Expr) -> Self {
        Self::Merge(clock, Box::new(if_true), Box::new(if_false))
    }

    /// Converts an `ExprKind<Expr>` to an `ExprKind<E>` by applying `f` recursively to subexpressions.
    pub fn map<F, E>(&self, mut f: F) -> Result<ExprKind<'i, E>>
    where
        F: FnMut(&Expr) -> Result<E>,
    {
        match self {
            Self::Lit(lit) => Ok(ExprKind::Lit(*lit)),
            Self::Ident(ident) => Ok(ExprKind::Ident(*ident)),
            Self::NodeApp(name, args) => {
                let args = args.iter().map(&mut f).collect::<Result<_>>()?;
                Ok(ExprKind::NodeApp(*name, args))
            }
            Self::IfThenElse(cond, if_true, if_false) => {
                Ok(ExprKind::if_then_else(f(cond)?, f(if_true)?, f(if_false)?))
            }
            Self::When(value, clock, expr) => Ok(ExprKind::when(*value, *clock, f(expr)?)),
            Self::Merge(clock, if_true, if_false) => {
                Ok(ExprKind::merge(*clock, f(if_true)?, f(if_false)?))
            }
            Self::UnOp(op, expr) => Ok(ExprKind::un_op(*op, f(expr)?)),
            Self::BinOp(op, lhs, rhs) => Ok(ExprKind::bin_op(*op, f(lhs)?, f(rhs)?)),
            Self::Tuple(exprs) => Ok(ExprKind::Tuple(
                exprs.iter().map(&mut f).collect::<Result<_>>()?,
            )),
        }
    }

    // Used only for analysis, not code generation
    pub fn is_stateful(&self) -> bool
    where
        Expr: crate::ast::Expr<'i>,
    {
        match self {
            Self::Lit(_) | Self::Ident(_) => false,
            Self::NodeApp(_, _) => true,
            Self::IfThenElse(cond, if_true, if_false) => {
                cond.is_stateful() || if_true.is_stateful() || if_false.is_stateful()
            }
            Self::When(_, _, expr) => expr.is_stateful(),
            Self::Merge(_, if_true, if_false) => if_true.is_stateful() || if_false.is_stateful(),
            Self::UnOp(_, expr) => expr.is_stateful(),
            Self::BinOp(op, _, _) if matches!(**op, BinOp::Arrow | BinOp::Fby) => true,
            Self::BinOp(_, lhs, rhs) => lhs.is_stateful() || rhs.is_stateful(),
            Self::Tuple(exprs) => exprs.iter().any(Expr::is_stateful),
        }
    }

    // Used only for analysis, not code generation
    pub fn is_constant(&self) -> bool
    where
        Expr: crate::ast::Expr<'i>,
    {
        match self {
            Self::Lit(_) => true,
            Self::Ident(_) | Self::NodeApp(_, _) | Self::Merge(_, _, _) => false,
            Self::IfThenElse(cond, if_true, if_false) => {
                cond.is_constant() && if_true.is_constant() && if_false.is_constant()
            }
            Self::When(_, _, expr) => expr.is_constant(),
            Self::UnOp(_, expr) => expr.is_constant(),
            Self::BinOp(op, _, _) if matches!(**op, BinOp::Arrow | BinOp::Fby) => false,
            Self::BinOp(_, lhs, rhs) => lhs.is_constant() && rhs.is_constant(),
            Self::Tuple(exprs) => exprs.iter().all(Expr::is_constant),
        }
    }
}

pub trait Expr<'i>: Sized {
    fn kind(&self) -> &ExprKind<'i, Self>;

    fn is_stateful(&self) -> bool {
        self.kind().is_stateful()
    }

    fn is_constant(&self) -> bool {
        self.kind().is_constant()
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct UntypedExpr<'i> {
    variant: ExprKind<'i, Self>,
    #[derive_where(skip)]
    span: Span<'i>,
}

impl<'i> UntypedExpr<'i> {
    pub fn new(expr: ExprKind<'i, Self>, span: Span<'i>) -> Self {
        Self {
            variant: expr,
            span,
        }
    }
}

impl<'i> Expr<'i> for UntypedExpr<'i> {
    fn kind(&self) -> &ExprKind<'i, Self> {
        &self.variant
    }
}

impl<'i> Spannable<'i> for UntypedExpr<'i> {
    fn span(&self) -> Span<'i> {
        self.span
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq; Expr)]
pub struct Equation<'i, Expr> {
    lvalues: Vec<SpannedName<'i>>,
    expr: Expr,
    #[derive_where(skip)]
    span: Span<'i>,
}

impl<'i, Expr> Equation<'i, Expr> {
    pub fn new(lvalues: Vec<SpannedName<'i>>, expr: Expr, span: Span<'i>) -> Self {
        Self {
            lvalues,
            expr,
            span,
        }
    }

    pub fn lvalues(&self) -> &[SpannedName<'i>] {
        &self.lvalues
    }

    pub fn expr(&self) -> &Expr {
        &self.expr
    }
}

impl<'i, Expr> Spannable<'i> for Equation<'i, Expr> {
    fn span(&self) -> Span<'i> {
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

pub fn merge_spans<'i>(lhs: Span<'i>, rhs: Span<'i>) -> Option<Span<'i>> {
    let input = lhs.get_input();
    (input.as_ptr() == rhs.get_input().as_ptr())
        .then(|| Span::new(input, lhs.start(), rhs.end()))
        .flatten()
}

#[derive(Clone, Debug, PartialEq)]
pub enum NodeItem<'i, Expr> {
    Equation(Equation<'i, Expr>),
    ResetBlock { body: Vec<Self>, condition: Expr },
}
