use pest::Span;

use crate::{
    ast::{BinOp, UnOp},
    error::{Error, Result},
    tast::{TypedEquation, TypedExpr, TypedExprVariant, TypedFile, TypedNode},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Initialization<'i> {
    Initialized,
    Unitialized { root: Span<'i> },
}

impl<'i> Initialization<'i> {
    pub fn and(self, other: Self) -> Self {
        match self {
            Self::Initialized => other,
            _ => self,
        }
    }
}

impl<'i> TypedExpr<'i> {
    pub fn require_initialized(&self) -> Result<()> {
        if let Initialization::Unitialized { root } = self.is_initialized()? {
            Err(Error::new(
                "this expression is not initialized, but is expected to be initialized",
                self.span(),
            )
            .hint("the uninitialized value originates from here", root))
        } else {
            Ok(())
        }
    }
    pub fn is_initialized(&self) -> Result<Initialization<'i>> {
        match self.variant() {
            TypedExprVariant::Lit(_) | TypedExprVariant::Ident(_) => {
                Ok(Initialization::Initialized)
            }
            TypedExprVariant::NodeApp(_, args) | TypedExprVariant::BuiltinCall(_, _, args) => {
                for arg in args {
                    arg.require_initialized()?;
                }
                Ok(Initialization::Initialized)
            }
            TypedExprVariant::IfThenElse(cond, if_true, if_false) => {
                cond.require_initialized()?;
                Ok(if_true.is_initialized()?.and(if_false.is_initialized()?))
            }
            TypedExprVariant::UnOp(op, expr) => {
                expr.require_initialized()?;
                match op {
                    UnOp::Pre => Ok(Initialization::Unitialized { root: self.span() }),
                    _ => Ok(Initialization::Initialized),
                }
            }
            TypedExprVariant::BinOp(op, lhs, rhs) => {
                lhs.require_initialized()?;
                match op {
                    BinOp::Arrow | BinOp::Fby => (),
                    _ => rhs.require_initialized()?,
                }
                Ok(Initialization::Initialized)
            }
            TypedExprVariant::Tuple(tpls) => tpls
                .iter()
                .try_fold(Initialization::Initialized, |acc, expr| {
                    Ok(acc.and(expr.is_initialized()?))
                }),
        }
    }
}

impl<'i> TypedEquation<'i> {
    pub fn validate(&self) -> Result<()> {
        self.expr().require_initialized()?;
        self.reset_every()
            .iter()
            .try_fold((), |(), eq| eq.require_initialized())
    }
}
impl<'i> TypedNode<'i> {
    pub fn validate(&self) -> Result<()> {
        for eq in self.equations() {
            eq.validate()?;
        }
        Ok(())
    }
}
impl<'i> TypedFile<'i> {
    pub fn validate_ref(&self) -> Result<()> {
        for node in self.nodes() {
            node.validate()?;
        }
        Ok(())
    }
    pub fn validate(self) -> Result<Self> {
        self.validate_ref()?;
        Ok(self)
    }
}
