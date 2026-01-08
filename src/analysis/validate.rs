use std::collections::HashSet;

use crate::{
    ast::{
        BinOp, Expr, ExprKind, Name, NodeItem, Spannable, TypedEquation, TypedExpr, TypedFile,
        TypedNode, TypedNodeItem, UnOp,
    },
    error::{Error, Result, Warnings},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArrowContext {
    No,
    Left,
    Right,
}

impl<'i> TypedExpr<'i> {
    fn used_vars(&self, mut acc: HashSet<Name>) -> HashSet<Name> {
        match self.kind() {
            ExprKind::Lit(_) => acc,
            ExprKind::Ident(var) => {
                acc.insert(**var);
                acc
            }
            ExprKind::NodeApp(_, args) => args.iter().fold(acc, |acc, arg| arg.used_vars(acc)),
            ExprKind::IfThenElse(cond, if_true, if_false) => {
                let acc = cond.used_vars(acc);
                let acc = if_true.used_vars(acc);
                if_false.used_vars(acc)
            }
            ExprKind::When(_, clock, expr) => {
                acc.insert(**clock);
                expr.used_vars(acc)
            }
            ExprKind::Merge(clock, if_true, if_false) => {
                acc.insert(**clock);
                let acc = if_true.used_vars(acc);
                if_false.used_vars(acc)
            }
            ExprKind::UnOp(_, expr) => expr.used_vars(acc),
            ExprKind::BinOp(_, lhs, rhs) => {
                let acc = lhs.used_vars(acc);
                rhs.used_vars(acc)
            }
            ExprKind::Tuple(exprs) => exprs.iter().fold(acc, |acc, expr| expr.used_vars(acc)),
        }
    }

    fn validate(&self, warnings: Warnings, check_init: bool) -> Result<Warnings> {
        if check_init {
            self.require_initialized()?;
        }
        Ok(self.inspect(warnings))
    }

    fn inspect(&self, warnings: Warnings) -> Warnings {
        let warnings = self.check_arrow(warnings, ArrowContext::No);
        match self.kind() {
            ExprKind::Lit(_) | ExprKind::Ident(_) => warnings,
            ExprKind::NodeApp(_, args) => args
                .iter()
                .fold(warnings, |warnings, arg| arg.inspect(warnings)),
            ExprKind::IfThenElse(cond, if_true, if_false) => {
                let warnings = cond.inspect(warnings);
                let warnings = if_true.inspect(warnings);
                if_false.inspect(warnings)
            }
            ExprKind::When(_, _, expr) => expr.inspect(warnings),
            ExprKind::Merge(_, if_true, if_false) => {
                let warnings = if_true.inspect(warnings);
                if_false.inspect(warnings)
            }
            ExprKind::UnOp(op, expr) => {
                let warnings = if matches!(**op, UnOp::Pre) && expr.is_constant() {
                    warnings.emit(
                        "using `pre` on a constant expression has no effect",
                        op.span(),
                    )
                } else {
                    warnings
                };
                expr.inspect(warnings)
            }
            ExprKind::BinOp(_, lhs, rhs) => {
                let warnings = lhs.inspect(warnings);
                rhs.inspect(warnings)
            }
            ExprKind::Tuple(exprs) => exprs
                .iter()
                .fold(warnings, |warnings, expr| expr.inspect(warnings)),
        }
    }

    fn check_arrow(&self, warnings: Warnings, context: ArrowContext) -> Warnings {
        match self.kind() {
            ExprKind::Lit(_) | ExprKind::Ident(_) => warnings,
            ExprKind::NodeApp(_, args) => args.iter().fold(warnings, |warnings, arg| {
                arg.check_arrow(warnings, ArrowContext::No)
            }),
            ExprKind::IfThenElse(cond, if_true, if_false) => {
                let warnings = cond.check_arrow(warnings, context);
                let warnings = if_true.check_arrow(warnings, context);
                if_false.check_arrow(warnings, context)
            }
            ExprKind::When(_, _, expr) => expr.check_arrow(warnings, ArrowContext::No),
            ExprKind::Merge(_, if_true, if_false) => {
                let warnings = if_true.check_arrow(warnings, ArrowContext::No);
                if_false.check_arrow(warnings, ArrowContext::No)
            }
            ExprKind::UnOp(op, expr) => {
                if **op == UnOp::Pre {
                    expr.check_arrow(warnings, ArrowContext::No)
                } else {
                    expr.check_arrow(warnings, context)
                }
            }
            ExprKind::BinOp(op, lhs, rhs) => {
                let warnings = if matches!(**op, BinOp::Arrow | BinOp::Fby) {
                    match context {
                        ArrowContext::Left => {
                            warnings.emit("this expression might be unused", rhs.span())
                        }
                        ArrowContext::Right => warnings
                            .emit("this initialization expression might be unused", lhs.span()),
                        ArrowContext::No => warnings,
                    }
                } else {
                    warnings
                };
                if **op == BinOp::Arrow {
                    let warnings = lhs.check_arrow(warnings, ArrowContext::Left);
                    rhs.check_arrow(warnings, ArrowContext::Right)
                } else {
                    let warnings = lhs.check_arrow(warnings, context);
                    rhs.check_arrow(warnings, context)
                }
            }
            ExprKind::Tuple(exprs) => exprs.iter().fold(warnings, |warnings, expr| {
                expr.check_arrow(warnings, context)
            }),
        }
    }

    fn require_initialized(&self) -> Result<()> {
        if self.is_initialized()? {
            Ok(())
        } else {
            Err(Error::new(
                "this expression is not initialized, but is expected to be initialized",
                self.span(),
            ))
        }
    }
    fn is_initialized(&self) -> Result<bool> {
        match self.kind() {
            ExprKind::Lit(_) | ExprKind::Ident(_) => Ok(true),
            ExprKind::NodeApp(_, args) => {
                for arg in args {
                    arg.require_initialized()?;
                }
                Ok(true)
            }
            ExprKind::IfThenElse(cond, if_true, if_false) => {
                let init = cond.is_initialized()?
                    && if_true.is_initialized()?
                    && if_false.is_initialized()?;
                Ok(init)
            }
            ExprKind::Merge(_, if_true, if_false) => {
                let init = if_true.is_initialized()? && if_false.is_initialized()?;
                Ok(init)
            }
            ExprKind::When(_, _, expr) => expr.is_initialized(),
            ExprKind::UnOp(op, expr) => match **op {
                UnOp::Pre => {
                    expr.require_initialized()?;
                    Ok(false)
                }
                _ => expr.is_initialized(),
            },
            ExprKind::BinOp(op, lhs, rhs) => match **op {
                BinOp::Arrow => {
                    let _ = rhs.is_initialized()?;
                    lhs.is_initialized()
                }
                BinOp::Fby => {
                    rhs.require_initialized()?;
                    lhs.is_initialized()
                }
                _ => Ok(lhs.is_initialized()? && rhs.is_initialized()?),
            },
            ExprKind::Tuple(tpls) => tpls
                .iter()
                .try_fold(true, |init, expr| Ok(init && expr.is_initialized()?)),
        }
    }
}

impl<'i> TypedEquation<'i> {
    fn validate(&self, warnings: Warnings, check_init: bool) -> Result<Warnings> {
        self.expr().validate(warnings, check_init)
    }

    fn used_vars(&self, acc: HashSet<Name>) -> HashSet<Name> {
        self.expr().used_vars(acc)
    }
}

impl<'i> TypedNodeItem<'i> {
    fn validate(&self, warnings: Warnings, check_init: bool) -> Result<Warnings> {
        match self {
            Self::Equation(equation) => equation.validate(warnings, check_init),
            Self::ResetBlock { body, condition } => {
                let warnings = condition.validate(warnings, check_init)?;
                let warnings = body.iter().try_fold(warnings, |warnings, item| {
                    item.validate(warnings, check_init)
                })?;
                if body.is_empty() {
                    Ok(warnings.emit("empty reset block", condition.span()))
                } else if body
                    .iter()
                    .all(|item| matches!(item, NodeItem::Equation(eq) if !eq.expr().is_stateful()))
                {
                    Ok(warnings.emit(
                        "this reset condition is applied to stateless equations only",
                        condition.span(),
                    ))
                } else {
                    Ok(warnings)
                }
            }
        }
    }

    fn used_vars(&self, acc: HashSet<Name>) -> HashSet<Name> {
        match self {
            Self::Equation(equation) => equation.used_vars(acc),
            Self::ResetBlock { body, condition } => {
                let acc = condition.used_vars(acc);
                body.iter().fold(acc, |acc, item| item.used_vars(acc))
            }
        }
    }
}

impl<'i> TypedNode<'i> {
    fn validate(&self, warnings: Warnings, check_init: bool) -> Result<Warnings> {
        let warnings = self.body().iter().try_fold(warnings, |warnings, item| {
            item.validate(warnings, check_init)
        })?;
        let used_vars = self
            .body()
            .iter()
            .fold(HashSet::new(), |acc, eq| eq.used_vars(acc));
        let used_vars = self.local_vars().iter().fold(used_vars, |mut acc, var| {
            if let Some(annot) = var.clock_annotation() {
                acc.insert(*annot.clock);
            }
            acc
        });

        let warnings =
            self.input_args()
                .iter()
                .chain(self.local_vars())
                .fold(warnings, |warnings, var| {
                    if used_vars.contains(&var.name()) {
                        warnings
                    } else {
                        warnings.emit(
                            format!("variable `{}` is never read", var.name()),
                            var.span(),
                        )
                    }
                });

        Ok(warnings)
    }
}

impl<'i> TypedFile<'i> {
    pub(super) fn validate(&self, check_init: bool) -> Result<Warnings> {
        self.nodes()
            .iter()
            .try_fold(Warnings::new(), |warnings, node| {
                node.validate(warnings, check_init)
            })
    }
}
