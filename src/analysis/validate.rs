use std::collections::HashSet;

use crate::{
    ast::{
        BinOp, Expr, ExprKind, Name, NodeItem, Span, Spannable, TypedEquation, TypedExpr,
        TypedFile, TypedNode, TypedNodeItem, UnOp,
    },
    error::{Error, Result, Warnings},
};

struct InitializationError<'i> {
    pub root: Span<'i>,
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
                let acc = if_false.used_vars(acc);
                acc
            }
            ExprKind::When(_, clock, expr) => {
                acc.insert(**clock);
                expr.used_vars(acc)
            }
            ExprKind::Merge(clock, if_true, if_false) => {
                acc.insert(**clock);
                let acc = if_true.used_vars(acc);
                let acc = if_false.used_vars(acc);
                acc
            }
            ExprKind::UnOp(_, expr) => expr.used_vars(acc),
            ExprKind::BinOp(_, lhs, rhs) => {
                let acc = lhs.used_vars(acc);
                let acc = rhs.used_vars(acc);
                acc
            }
            ExprKind::Tuple(exprs) => exprs.iter().fold(acc, |acc, expr| expr.used_vars(acc)),
        }
    }

    fn validate(&self, warnings: Warnings) -> Result<Warnings> {
        self.require_initialized(0)?;
        Ok(self.inspect(warnings))
    }

    fn inspect(&self, warnings: Warnings) -> Warnings {
        match self.kind() {
            ExprKind::Lit(_) | ExprKind::Ident(_) => warnings,
            ExprKind::NodeApp(_, args) => args
                .iter()
                .fold(warnings, |warnings, arg| arg.inspect(warnings)),
            ExprKind::IfThenElse(cond, if_true, if_false) => {
                let warnings = cond.inspect(warnings);
                let warnings = if_true.inspect(warnings);
                let warnings = if_false.inspect(warnings);
                warnings
            }
            ExprKind::When(_, _, expr) => expr.inspect(warnings),
            ExprKind::Merge(_, if_true, if_false) => {
                let warnings = if_true.inspect(warnings);
                let warnings = if_false.inspect(warnings);
                warnings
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
                let warnings = rhs.inspect(warnings);
                warnings
            }
            ExprKind::Tuple(exprs) => exprs
                .iter()
                .fold(warnings, |warnings, expr| expr.inspect(warnings)),
        }
    }

    fn require_initialized(&self, depth: usize) -> Result<()> {
        if let Err(InitializationError { root }) = self.check_initialized(depth) {
            Err(Error::new(
                "this expression is not initialized, but is expected to be initialized",
                self.span(),
            )
            .hint("the uninitialized value originates from here", root))
        } else {
            Ok(())
        }
    }
    fn check_initialized(&self, depth: usize) -> std::result::Result<(), InitializationError<'i>> {
        match self.kind() {
            ExprKind::Lit(_) | ExprKind::Ident(_) => Ok(()),
            ExprKind::NodeApp(_, args) => args
                .iter()
                .try_fold((), |(), arg| arg.check_initialized(depth)),
            ExprKind::IfThenElse(cond, if_true, if_false) => {
                cond.check_initialized(depth)?;
                if_true.check_initialized(depth)?;
                if_false.check_initialized(depth)?;
                Ok(())
            }
            ExprKind::Merge(_, if_true, if_false) => {
                if_true.check_initialized(depth)?;
                if_false.check_initialized(depth)?;
                Ok(())
            }
            ExprKind::When(_, _, expr) => expr.check_initialized(depth),
            ExprKind::UnOp(op, expr) => match **op {
                UnOp::Pre if depth == 0 => Err(InitializationError { root: self.span() }),
                UnOp::Pre => expr.check_initialized(depth - 1),
                _ => expr.check_initialized(depth),
            },
            ExprKind::BinOp(op, lhs, rhs) => {
                lhs.check_initialized(depth)?;
                match **op {
                    BinOp::Arrow | BinOp::Fby => rhs.check_initialized(depth + 1),
                    _ => rhs.check_initialized(depth),
                }
            }
            ExprKind::Tuple(tpls) => tpls
                .iter()
                .try_fold((), |(), expr| expr.check_initialized(depth)),
        }
    }
}

impl<'i> TypedEquation<'i> {
    fn validate(&self, warnings: Warnings) -> Result<Warnings> {
        self.expr().validate(warnings)
    }

    fn used_vars(&self, acc: HashSet<Name>) -> HashSet<Name> {
        self.expr().used_vars(acc)
    }
}

impl<'i> TypedNodeItem<'i> {
    fn validate(&self, warnings: Warnings) -> Result<Warnings> {
        match self {
            Self::Equation(equation) => equation.validate(warnings),
            Self::ResetBlock { body, condition } => {
                let warnings = condition.validate(warnings)?;
                let warnings = body
                    .iter()
                    .try_fold(warnings, |warnings, item| item.validate(warnings))?;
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
    fn validate(&self, warnings: Warnings) -> Result<Warnings> {
        let warnings = self
            .body()
            .iter()
            .try_fold(warnings, |warnings, item| item.validate(warnings))?;
        let used_vars = self
            .body()
            .iter()
            .fold(HashSet::new(), |acc, eq| eq.used_vars(acc));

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
    pub(super) fn validate(&self) -> Result<Warnings> {
        self.nodes()
            .iter()
            .try_fold(Warnings::new(), |warnings, node| node.validate(warnings))
    }
}
