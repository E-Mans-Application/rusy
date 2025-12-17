use crate::ast::{BinOp, TypedEquation, TypedExpr, TypedExprVariant, TypedFile, TypedNode};

impl<'i> TypedExpr<'i> {
    pub fn rewrite(self) -> Self {
        self.map(|variant, typ, span| {
            let variant = match variant {
                TypedExprVariant::Ident(id) => TypedExprVariant::Ident(id),
                TypedExprVariant::Lit(lit) => TypedExprVariant::Lit(lit),
                TypedExprVariant::IfThenElse(cond, if_true, if_false) => {
                    TypedExprVariant::if_then_else(
                        cond.rewrite(),
                        if_true.rewrite(),
                        if_false.rewrite(),
                    )
                }
                TypedExprVariant::NodeApp(node, args) => {
                    let args = args.into_iter().map(Self::rewrite).collect();
                    TypedExprVariant::NodeApp(node, args)
                }
                TypedExprVariant::BuiltinCall(app, body, args) => {
                    let args = args.into_iter().map(Self::rewrite).collect();
                    TypedExprVariant::BuiltinCall(app, body, args)
                }
                TypedExprVariant::When(value, clock, expr) => {
                    TypedExprVariant::when(value, clock, expr.rewrite())
                }
                TypedExprVariant::UnOp(op, expr) => TypedExprVariant::un_op(op, expr.rewrite()),
                TypedExprVariant::BinOp(BinOp::Fby, lhs, rhs) => {
                    let rhs_span = rhs.span();
                    let rhs_typ = rhs.typ().clone();

                    TypedExprVariant::bin_op(
                        BinOp::Arrow,
                        lhs.rewrite(),
                        Self::new(
                            TypedExprVariant::un_op(crate::ast::UnOp::Pre, rhs.rewrite()),
                            rhs_typ,
                            rhs_span,
                        ),
                    )
                }
                TypedExprVariant::BinOp(op, lhs, rhs) => {
                    TypedExprVariant::bin_op(op, lhs.rewrite(), rhs.rewrite())
                }
                TypedExprVariant::Tuple(exprs) => {
                    TypedExprVariant::Tuple(exprs.into_iter().map(Self::rewrite).collect())
                }
            };
            Self::new(variant, typ, span)
        })
    }
}

impl<'i> TypedEquation<'i> {
    pub fn rewrite(self) -> Self {
        self.map(|lvalues, expr, reset_every, span| {
            Self::new(
                lvalues,
                expr.rewrite(),
                reset_every.into_iter().map(TypedExpr::rewrite).collect(),
                span,
            )
        })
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
