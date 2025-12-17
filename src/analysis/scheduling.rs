use std::collections::HashSet;

use crate::{
    ast::{
        BinOp, Ident, Span, SpannedIdent, TypedEquation, TypedExpr, TypedExprVariant, TypedFile,
        TypedNode, Var, UnOp,
    },
    error::{Error, Result},
};

impl TypedExpr<'_> {
    pub fn instant_dep(&self, mut acc: HashSet<Ident>) -> HashSet<Ident> {
        match self.variant() {
            TypedExprVariant::Lit(_) => acc,
            TypedExprVariant::Ident(var) => {
                acc.insert(var.ident().clone());
                acc
            }
            TypedExprVariant::NodeApp(_, exprs)
            | TypedExprVariant::BuiltinCall(_, _, exprs)
            | TypedExprVariant::Tuple(exprs) => {
                exprs.iter().fold(acc, |acc, expr| expr.instant_dep(acc))
            }
            TypedExprVariant::IfThenElse(cond, if_true, if_false) => {
                let acc = cond.instant_dep(acc);
                let acc = if_true.instant_dep(acc);
                let acc = if_false.instant_dep(acc);
                acc
            }
            TypedExprVariant::When(_, clock, expr) => {
                acc.insert(clock.ident().clone());
                expr.instant_dep(acc)
            }
            TypedExprVariant::BinOp(op, lhs, rhs) => {
                let acc = lhs.instant_dep(acc);
                let acc = if *op == BinOp::Fby {
                    acc
                } else {
                    rhs.instant_dep(acc)
                };
                acc
            }
            TypedExprVariant::UnOp(UnOp::Pre, _) => acc,
            TypedExprVariant::UnOp(_, expr) => expr.instant_dep(acc),
        }
    }
}

impl<'i> TypedNode<'i> {
    pub fn schedule(self) -> Result<Self> {
        self.map(|signature, local_vars, equations| {
            let scheduler = Scheduler::new(equations, signature.input_args(), signature.span());
            let scheduled_equations = scheduler.collect::<Result<_>>()?;

            Ok(Self::new(signature, local_vars, scheduled_equations))
        })
    }
}

impl<'i> TypedFile<'i> {
    pub fn schedule(self) -> Result<Self> {
        self.map(|nodes| {
            let nodes = nodes
                .into_iter()
                .map(TypedNode::schedule)
                .collect::<Result<_>>()?;
            Ok(Self::new(nodes))
        })
    }
}

struct Scheduler<'i> {
    graph: Vec<(TypedEquation<'i>, HashSet<Ident>)>,
    span: Span<'i>,
}

impl<'i> Scheduler<'i> {
    pub fn new(
        equations: Vec<TypedEquation<'i>>,
        input_vars: &[Var<'i>],
        span: Span<'i>,
    ) -> Self {
        let mut graph = Vec::with_capacity(equations.len());
        for eq in equations {
            let dependency = eq.expr().instant_dep(HashSet::new());
            let mut dependency = eq
                .reset_every()
                .iter()
                .fold(dependency, |dependency, expr| expr.instant_dep(dependency));

            for input_var in input_vars {
                dependency.remove(input_var.name());
            }
            graph.push((eq, dependency));
        }

        Self { graph, span }
    }

    pub fn is_empty(&self) -> bool {
        self.graph.is_empty()
    }

    fn remove_dependency(&mut self, scheduled: &[SpannedIdent<'i>]) {
        for (_, dep) in &mut self.graph {
            for lvalue in scheduled {
                dep.remove(lvalue.ident());
            }
        }
    }

    pub fn schedule_next(&mut self) -> Option<TypedEquation<'i>> {
        for (i, (_, dep)) in self.graph.iter().enumerate() {
            if dep.is_empty() {
                let scheduled = self.graph.swap_remove(i).0;
                self.remove_dependency(scheduled.lvalues());
                return Some(scheduled);
            }
        }
        None
    }
}

impl<'i> Iterator for Scheduler<'i> {
    type Item = Result<TypedEquation<'i>>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(equation) = self.schedule_next() {
            Some(Ok(equation))
        } else if self.is_empty() {
            None
        } else {
            let err = Error::new("causality constraint violation", self.span);
            let err = self.graph.iter().fold(err, |err, (eq, dep)| {
                let dep_str = dep.iter().map(|d| &**d).collect::<Vec<_>>().join(", ");
                let err = err.hint(
                    format!(
                        "this equation could not be scheduled because it still depends on {dep_str}"
                    ),
                    eq.span(),
                );
                eq.reset_every().iter().fold(err, |err, expr| {
                    if let Some(_) = expr.instant_dep(HashSet::new()).intersection(dep).next() {
                        err.hint(
                            "causality violation may come from this reset condition",
                            expr.span(),
                        )
                    } else {
                        err
                    }
                })
            });

            self.graph.clear();
            Some(Err(err))
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (1.min(self.graph.len()), Some(self.graph.len()))
    }
}
