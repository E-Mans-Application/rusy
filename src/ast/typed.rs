use std::{fmt::Display, iter::Copied, rc::Rc};

use derive_more::From;
use derive_where::derive_where;

use crate::{
    ast::{
        ClockedVar, Equation, Expr, ExprKind, FileAst, Node, NodeItem, Span, Spannable,
        UntypedExpr, Var, VarType,
    },
    error::{Error, Result},
    pretty::DisplayList,
    utils::collect_one_or_many,
};

#[derive(Clone, Debug, Hash, PartialEq, Eq, From)]
pub enum ExprType {
    #[from]
    Base(VarType),
    /// Note that the type system flattens tuples
    Tuple(Rc<[VarType]>),
}

impl<'a> IntoIterator for &'a ExprType {
    type IntoIter = Copied<std::slice::Iter<'a, VarType>>;
    type Item = VarType;

    fn into_iter(self) -> Self::IntoIter {
        self.iter().copied()
    }
}

impl From<&VarType> for ExprType {
    fn from(value: &VarType) -> Self {
        Self::from(*value)
    }
}
impl From<&[VarType]> for ExprType {
    fn from(value: &[VarType]) -> Self {
        match value {
            [typ] => Self::Base(*typ),
            _ => Self::Tuple(value.into()),
        }
    }
}

impl ExprType {
    pub fn as_slice(&self) -> &[VarType] {
        match self {
            Self::Base(typ) => std::slice::from_ref(typ),
            Self::Tuple(tuple) => tuple,
        }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, VarType> {
        self.as_slice().iter()
    }
}

impl FromIterator<VarType> for ExprType {
    fn from_iter<T: IntoIterator<Item = VarType>>(iter: T) -> Self {
        collect_one_or_many(iter, Self::Base, Self::Tuple)
    }
}
impl<'a> FromIterator<&'a VarType> for ExprType {
    fn from_iter<T: IntoIterator<Item = &'a VarType>>(iter: T) -> Self {
        Self::from_iter(iter.into_iter().copied())
    }
}

impl ExprType {
    pub fn check_type(&self, expected: &ExprType, span: Span<'_>) -> Result<()> {
        if self == expected {
            Ok(())
        } else if self.is_numeric() && expected.is_numeric() {
            Err(Error::wrong_type(expected, self, span).hint(
                "consider using `real(...)` or `int(...)` to cast to the expected type",
                span,
            ))
        } else {
            Err(Error::wrong_type(expected, self, span))
        }
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, Self::Base(VarType::Float | VarType::Int))
    }

    pub fn is_tuple(&self) -> bool {
        matches!(self, Self::Tuple(_))
    }

    pub fn tuple_len(&self) -> usize {
        match self {
            Self::Tuple(tuple) => tuple.len(),
            _ => 1,
        }
    }
}

impl Display for ExprType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Base(var) => write!(f, "{var}"),
            Self::Tuple(types) => {
                write!(
                    f,
                    "({})",
                    DisplayList {
                        values: types,
                        sep: "*"
                    }
                )?;
                Ok(())
            }
        }
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct TypedExpr<'i> {
    variant: ExprKind<'i, Self>,
    typ: ExprType,
    #[derive_where(skip)]
    span: Span<'i>,
}

impl<'i> TypedExpr<'i> {
    pub fn new(variant: ExprKind<'i, Self>, typ: ExprType, span: Span<'i>) -> Self {
        Self { variant, typ, span }
    }

    pub fn typ(&self) -> &ExprType {
        &self.typ
    }
}

impl<'i> Expr<'i> for TypedExpr<'i> {
    fn kind(&self) -> &ExprKind<'i, Self> {
        &self.variant
    }
}

impl<'i> Spannable<'i> for TypedExpr<'i> {
    fn span(&self) -> Span<'i> {
        self.span
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq; Clock)]
pub struct ClockedExpr<'i, Clock = super::Clock> {
    variant: ExprKind<'i, Self>,
    typ: ExprType,
    clock: Clock,
    #[derive_where(skip)]
    span: Span<'i>,
}

impl<'i, Clock> ClockedExpr<'i, Clock> {
    pub fn new(variant: ExprKind<'i, Self>, typ: ExprType, clock: Clock, span: Span<'i>) -> Self {
        Self {
            variant,
            typ,
            clock,
            span,
        }
    }

    pub fn kind(&self) -> &ExprKind<'i, Self> {
        &self.variant
    }

    pub fn typ(&self) -> &ExprType {
        &self.typ
    }

    pub fn clock(&self) -> &Clock {
        &self.clock
    }
}

impl<'i, Clock> Expr<'i> for ClockedExpr<'i, Clock> {
    fn kind(&self) -> &ExprKind<'i, Self> {
        &self.variant
    }
}

impl<'i, Clock> Spannable<'i> for ClockedExpr<'i, Clock> {
    fn span(&self) -> Span<'i> {
        self.span
    }
}

pub type UntypedExprKind<'i> = ExprKind<'i, UntypedExpr<'i>>;
pub type TypedExprKind<'i> = ExprKind<'i, TypedExpr<'i>>;
pub type ClockedExprKind<'i, Clock = super::Clock> = ExprKind<'i, ClockedExpr<'i, Clock>>;

pub type UntypedEquation<'i> = Equation<'i, UntypedExpr<'i>>;
pub type TypedEquation<'i> = Equation<'i, TypedExpr<'i>>;
pub type ClockedEquation<'i, Clock = super::Clock> = Equation<'i, ClockedExpr<'i, Clock>>;

pub type UntypedNodeItem<'i> = NodeItem<'i, UntypedExpr<'i>>;
pub type TypedNodeItem<'i> = NodeItem<'i, TypedExpr<'i>>;
pub type ClockedNodeItem<'i, Clock = super::Clock> = NodeItem<'i, ClockedExpr<'i, Clock>>;

pub type UntypedNode<'i> = Node<'i, Var<'i>, UntypedExpr<'i>>;
pub type TypedNode<'i> = Node<'i, Var<'i>, TypedExpr<'i>>;
pub type ClockedNode<'i, Clock = super::Clock> = Node<'i, ClockedVar<'i>, ClockedExpr<'i, Clock>>;

pub type UntypedFile<'i> = FileAst<UntypedNode<'i>>;
pub type TypedFile<'i> = FileAst<TypedNode<'i>>;
pub type ClockedFile<'i> = FileAst<ClockedNode<'i>>;
