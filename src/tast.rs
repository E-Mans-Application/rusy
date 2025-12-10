use std::{fmt::Display, sync::Arc};

use pest::Span;

use crate::{
    ast::{BinOp, Literal, SpannedIdent, UnOp, VarType},
    error::{Error, Result},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprType {
    Base(VarType),
    Tuple(Arc<[ExprType]>),
}

impl ExprType {
    pub fn check_type(&self, expected: &ExprType, span: Span<'_>) -> Result<()> {
        if self == expected {
            Ok(())
        } else if self.is_numeric() && expected.is_numeric() {
            Err(Error::wrong_type(expected, self, span).hint(Error::new(
                "consider using `real_of_int` or `int_of_real`",
                span,
            )))
        } else {
            Err(Error::wrong_type(expected, self, span))
        }
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, Self::Base(VarType::Float | VarType::Int))
    }
}

impl From<VarType> for ExprType {
    fn from(value: VarType) -> Self {
        Self::Base(value)
    }
}
impl From<&[VarType]> for ExprType {
    fn from(value: &[VarType]) -> Self {
        value.iter().collect()
    }
}
impl FromIterator<Self> for ExprType {
    fn from_iter<T: IntoIterator<Item = Self>>(iter: T) -> Self {
        let types = iter.into_iter().collect::<Arc<_>>();
        if types.len() == 1 {
            types[0].clone()
        } else {
            Self::Tuple(types)
        }
    }
}

impl<'a> FromIterator<&'a VarType> for ExprType {
    fn from_iter<T: IntoIterator<Item = &'a VarType>>(iter: T) -> Self {
        Self::from_iter(iter.into_iter().copied())
    }
}
impl FromIterator<VarType> for ExprType {
    fn from_iter<T: IntoIterator<Item = VarType>>(iter: T) -> Self {
        Self::from_iter(iter.into_iter().map(Self::Base))
    }
}

impl Display for ExprType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Base(var) => write!(f, "{var}"),
            Self::Tuple(types) => {
                write!(f, "(")?;
                for typ in &**types {
                    write!(f, "{typ}, ")?;
                }
                write!(f, ")")?;
                Ok(())
            }
        }
    }
}

impl UnOp {
    pub fn output_type(self, input_type: &ExprType, span: Span<'_>) -> Result<ExprType> {
        match self {
            Self::Pre => Ok(input_type.clone()),
            Self::Minus => {
                if input_type.is_numeric() {
                    Ok(input_type.clone())
                } else {
                    Err(Error::new(
                        format!("operator `-` cannot be applied to operand of type {input_type}"),
                        span,
                    ))
                }
            }
            Self::Not => {
                if *input_type == ExprType::Base(VarType::Bool) {
                    Ok(ExprType::Base(VarType::Bool))
                } else {
                    Err(Error::new(
                        format!("operand of type {input_type} cannot be negated"),
                        span,
                    ))
                }
            }
        }
    }

    pub fn apply<'a>(self, expr: TypedExpr<'a>, span: Span<'a>) -> Result<TypedExpr<'a>> {
        let typ = self.output_type(expr.typ(), span)?;

        Ok(TypedExpr::new(
            TypedExprVariant::un_op(self, expr),
            typ,
            span,
        ))
    }
}
impl BinOp {
    pub fn apply<'a>(
        self,
        lhs: TypedExpr<'a>,
        rhs: TypedExpr<'a>,
        span: Span<'a>,
    ) -> Result<TypedExpr<'a>> {
        let output_type = match self {
            Self::And | Self::Or | Self::Impl => {
                lhs.check_type(&VarType::Bool.into())?;
                rhs.check_type(&VarType::Bool.into())?;
                VarType::Bool.into()
            }
            Self::Plus | Self::Minus | Self::Mul | Self::Div => {
                fn casted(expr: TypedExpr) -> TypedExpr {
                    assert_eq!(expr.typ(), &ExprType::Base(VarType::Int));
                    let span = expr.span();
                    TypedExpr::new(
                        TypedExprVariant::FunApp(Function::CastIntToFloat, vec![expr]),
                        ExprType::Base(VarType::Float),
                        span,
                    )
                }

                match (lhs.typ(), rhs.typ()) {
                    (ExprType::Base(VarType::Int), ExprType::Base(VarType::Int)) => {
                        VarType::Int.into()
                    }
                    (ExprType::Base(VarType::Float), ExprType::Base(VarType::Float)) => {
                        VarType::Float.into()
                    }
                    (ExprType::Base(VarType::Float), ExprType::Base(VarType::Int)) => {
                        return self.apply(lhs, casted(rhs), span);
                    }
                    (ExprType::Base(VarType::Int), ExprType::Base(VarType::Float)) => {
                        return self.apply(casted(lhs), rhs, span);
                    }
                    (l, r) => {
                        return Err(Error::new(
                            format!(
                                "arithmetic operation cannot be applied to operands of type {l} and {r}"
                            ),
                            span,
                        ));
                    }
                }
            }
            Self::Mod => {
                lhs.check_type(&VarType::Int.into())?;
                rhs.check_type(&VarType::Int.into())?;
                VarType::Int.into()
            }
            Self::Eq | Self::Neq => {
                rhs.check_type(lhs.typ())?;
                VarType::Bool.into()
            }
            Self::Gt | Self::Ge | Self::Lt | Self::Le => {
                if lhs.typ().is_numeric() && rhs.typ().is_numeric() {
                    rhs.check_type(lhs.typ())?;
                    VarType::Bool.into()
                } else {
                    return Err(Error::new(
                        format!(
                            "cannot compare operands of types {} and {}",
                            lhs.typ(),
                            rhs.typ()
                        ),
                        span,
                    ));
                }
            }
            Self::Arrow => {
                rhs.check_type(lhs.typ())?;
                lhs.typ().clone()
            }
        };

        Ok(TypedExpr::new(
            TypedExprVariant::bin_op(self, lhs, rhs),
            output_type,
            span,
        ))
    }
}

pub enum Function<'a> {
    CastIntToFloat,
    CastFloatToInt,
    Node(SpannedIdent<'a>),
}

pub enum TypedExprVariant<'a> {
    Lit(Literal),
    Ident(SpannedIdent<'a>),
    FunApp(Function<'a>, Vec<TypedExpr<'a>>),
    IfThenElse(Box<TypedExpr<'a>>, Box<TypedExpr<'a>>, Box<TypedExpr<'a>>),
    UnOp(UnOp, Box<TypedExpr<'a>>),
    BinOp(BinOp, Box<TypedExpr<'a>>, Box<TypedExpr<'a>>),
    Tuple(Vec<TypedExpr<'a>>),
}

impl<'a> TypedExprVariant<'a> {
    pub fn un_op(op: UnOp, expr: TypedExpr<'a>) -> Self {
        Self::UnOp(op, Box::new(expr))
    }
    pub fn bin_op(op: BinOp, lhs: TypedExpr<'a>, rhs: TypedExpr<'a>) -> Self {
        Self::BinOp(op, Box::new(lhs), Box::new(rhs))
    }
    pub fn if_then_else(
        cond: TypedExpr<'a>,
        if_true: TypedExpr<'a>,
        if_false: TypedExpr<'a>,
    ) -> Self {
        Self::IfThenElse(Box::new(cond), Box::new(if_true), Box::new(if_false))
    }
}

pub struct TypedExpr<'a> {
    variant: TypedExprVariant<'a>,
    typ: ExprType,
    span: Span<'a>,
}

impl<'a> TypedExpr<'a> {
    pub fn new(variant: TypedExprVariant<'a>, typ: ExprType, span: Span<'a>) -> Self {
        Self { variant, typ, span }
    }

    pub fn typ(&self) -> &ExprType {
        &self.typ
    }

    pub fn span(&self) -> Span<'a> {
        self.span
    }

    pub fn check_type(&self, expected: &ExprType) -> Result<()> {
        self.typ.check_type(expected, self.span)
    }
}
