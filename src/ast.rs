use derive_where::derive_where;
use pest::Span;

pub type Ident = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    Fby,
    Impl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    pub fn variant(&self) -> &ExprVariant<'a> {
        &self.variant
    }

    pub fn span(&self) -> Span<'a> {
        self.span
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    TInt,
    TFloat,
    TBool,
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct Var<'a> {
    name: Ident,
    typ: Type,
    #[derive_where(skip)]
    span: Span<'a>,
}

impl<'a> Var<'a> {
    pub fn new(name: Ident, typ: Type, span: Span<'a>) -> Self {
        Self { name, typ, span }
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

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct Node<'a> {
    name: Ident,
    params: Vec<Var<'a>>,
    returns: Vec<Var<'a>>,
    local_vars: Vec<Var<'a>>,
    equations: Vec<Equation<'a>>,
    #[derive_where(skip)]
    span: Span<'a>,
}

impl<'a> Node<'a> {
    pub fn new(
        name: Ident,
        params: Vec<Var<'a>>,
        returns: Vec<Var<'a>>,
        local_vars: Vec<Var<'a>>,
        equations: Vec<Equation<'a>>,
        span: Span<'a>,
    ) -> Self {
        Self {
            name,
            params,
            returns,
            local_vars,
            equations,
            span,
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
