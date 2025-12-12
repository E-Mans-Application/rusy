use crate::{
    ast::{BinOp, UnOp},
    tast::{TypedEquation, TypedExpr, TypedExprVariant, TypedFile, TypedNode},
};

impl<'i> TypedExpr<'i> {
    pub fn rewrite(self) -> Self {
        self.map(|variant, typ, span| match variant {
            variant @ (TypedExprVariant::Lit(_) | TypedExprVariant::Ident(_)) => {
                Self::new(variant, typ, span)
            }
            TypedExprVariant::FunApp(f, args) => Self::new(
                TypedExprVariant::FunApp(f, args.into_iter().map(Self::rewrite).collect()),
                typ,
                span,
            ),
            TypedExprVariant::IfThenElse(cond, if_true, if_false) => Self::new(
                TypedExprVariant::if_then_else(
                    cond.rewrite(),
                    if_true.rewrite(),
                    if_false.rewrite(),
                ),
                typ,
                span,
            ),
            TypedExprVariant::UnOp(UnOp::Pre, expr) => {
                expr.map(|variant, _, subspan| match variant {
                    TypedExprVariant::Lit(lit) => {
                        Self::new(TypedExprVariant::Lit(lit), typ, subspan)
                    }
                    TypedExprVariant::Ident(ident) => {
                        Self::new(TypedExprVariant::Ident(ident), typ, span).pre()
                    }
                    TypedExprVariant::FunApp(f, args) => {
                        Self::new(TypedExprVariant::FunApp(f, args), typ, span)
                            .rewrite()
                            .pre()
                    }
                    TypedExprVariant::IfThenElse(cond, if_true, if_false) => Self::new(
                        TypedExprVariant::if_then_else(cond.pre(), if_true.pre(), if_false.pre()),
                        typ,
                        subspan,
                    )
                    .rewrite(),
                    TypedExprVariant::UnOp(UnOp::Pre, _) => unreachable!(),
                    TypedExprVariant::UnOp(op, expr) => {
                        Self::new(TypedExprVariant::un_op(op, expr.pre()), typ, subspan).rewrite()
                    }
                    TypedExprVariant::BinOp(BinOp::Arrow, lhs, rhs) => Self::new(
                        TypedExprVariant::BinOp(BinOp::Arrow, lhs, rhs),
                        typ,
                        subspan,
                    )
                    .rewrite()
                    .pre(),
                    TypedExprVariant::BinOp(op, lhs, rhs) => Self::new(
                        TypedExprVariant::bin_op(op, lhs.pre(), rhs.pre()),
                        typ,
                        subspan,
                    )
                    .rewrite(),
                    TypedExprVariant::Tuple(tuple) => Self::new(
                        TypedExprVariant::Tuple(tuple.into_iter().map(TypedExpr::pre).collect()),
                        typ,
                        subspan,
                    )
                    .rewrite(),
                })
            }
            TypedExprVariant::UnOp(op, expr) => {
                Self::new(TypedExprVariant::un_op(op, expr.rewrite()), typ, span)
            }
            TypedExprVariant::BinOp(op, lhs, rhs) => Self::new(
                TypedExprVariant::bin_op(op, lhs.rewrite(), rhs.rewrite()),
                typ,
                span,
            ),
            TypedExprVariant::Tuple(tuple) => Self::new(
                TypedExprVariant::Tuple(tuple.into_iter().map(Self::rewrite).collect()),
                typ,
                span,
            ),
        })
    }

    fn pre(self) -> Self {
        let span = self.span();
        let typ = self.typ().clone();

        Self::new(TypedExprVariant::un_op(UnOp::Pre, self), typ, span)
    }
}

impl<'i> TypedEquation<'i> {
    pub fn rewrite(self) -> Self {
        self.map(|lvalues, expr, span| Self::new(lvalues, expr.rewrite(), span))
    }
}

impl<'i> TypedNode<'i> {
    pub fn rewrite(self) -> Self {
        self.map(|signature, local_vars, equations| {
            Self::new(
                signature,
                local_vars,
                equations.into_iter().map(TypedEquation::rewrite).collect(),
            )
        })
    }
}

impl<'i> TypedFile<'i> {
    pub fn rewrite(self) -> Self {
        self.map(|nodes| Self::new(nodes.into_iter().map(TypedNode::rewrite).collect()))
    }
}
