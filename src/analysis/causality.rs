use std::collections::{HashMap, HashSet};

use auto_enums::auto_enum;

use crate::{
    ast::{
        BinOp, Expr, Name, Span, Spannable, SpannedName, TypedEquation, TypedExpr, TypedExprKind,
        TypedFile, TypedNode, TypedNodeItem, UnOp,
    },
    error::{Error, Result},
};

impl<'i> TypedExpr<'i> {
    fn instant_dep<'a>(&self, acc: DependencyBuilder<'a>) -> DependencyBuilder<'a>
    where
        'i: 'a,
    {
        match self.kind() {
            TypedExprKind::Lit(_) => acc,
            TypedExprKind::Ident(var) => acc.insert(*var),
            TypedExprKind::NodeApp(_, exprs) | TypedExprKind::Tuple(exprs) => {
                exprs.iter().fold(acc, |acc, expr| expr.instant_dep(acc))
            }
            TypedExprKind::IfThenElse(cond, if_true, if_false) => {
                let acc = cond.instant_dep(acc);
                let acc = if_true.instant_dep(acc);
                let acc = if_false.instant_dep(acc);
                acc
            }
            TypedExprKind::Merge(clock, if_true, if_false) => {
                let acc = acc.insert(*clock);
                let acc = if_true.instant_dep(acc);
                if_false.instant_dep(acc)
            }
            TypedExprKind::When(_, clock, expr) => {
                let acc = acc.insert(*clock);
                expr.instant_dep(acc)
            }
            TypedExprKind::BinOp(op, lhs, rhs) => {
                let acc = lhs.instant_dep(acc);
                let acc = if **op == BinOp::Fby {
                    acc
                } else {
                    rhs.instant_dep(acc)
                };
                acc
            }
            TypedExprKind::UnOp(op, _) if **op == UnOp::Pre => acc,
            TypedExprKind::UnOp(_, expr) => expr.instant_dep(acc),
        }
    }
}

impl<'i> TypedNodeItem<'i> {
    #[auto_enum(Iterator)]
    fn equations_dependencies<'a>(
        &self,
        acc: DependencyBuilder<'a>,
    ) -> impl Iterator<Item = (&TypedEquation<'i>, DependencyBuilder<'a>)>
    where
        'i: 'a,
    {
        match self {
            Self::Equation(equation) => {
                let deps = equation.expr().instant_dep(acc);
                std::iter::once((equation, deps))
            }
            Self::ResetBlock { body, condition } => {
                let acc = condition.instant_dep(acc);
                body.iter()
                    .flat_map(|item| item.equations_dependencies(acc.clone()))
                    .collect::<Vec<_>>()
                    .into_iter()
            }
        }
    }
}

impl<'i> TypedNode<'i> {
    fn check_causality(&self) -> Result<()> {
        let mut input_vars = HashSet::new();
        for var in self.input_args() {
            input_vars.insert(*var.name());
        }

        let mut graph = vec![];
        for item in self.body() {
            graph.extend(
                item.equations_dependencies(DependencyBuilder::new(&input_vars))
                    .map(|(idents, deps)| (idents, deps.build())),
            );
        }
        let mut graph = Graph::new(graph);

        while !graph.is_empty() {
            if !graph.pop() {
                return Err(graph.make_causality_error(self.span()));
            }
        }
        Ok(())
    }
}

impl<'i> TypedFile<'i> {
    pub(super) fn check_causality(&self) -> Result<()> {
        for node in self.nodes() {
            node.check_causality()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct DependencyBuilder<'a> {
    input: &'a HashSet<Name>,
    dependencies: HashMap<Name, Span<'a>>,
}

impl<'a> DependencyBuilder<'a> {
    fn new(input: &'a HashSet<Name>) -> Self {
        Self {
            input,
            dependencies: HashMap::new(),
        }
    }

    fn insert(mut self, var: SpannedName<'a>) -> Self {
        if !self.input.contains(&var) {
            self.dependencies.insert(*var, var.span());
        }
        self
    }

    fn build(self) -> HashMap<Name, Span<'a>> {
        self.dependencies
    }
}

#[derive(Clone, Debug)]
struct Graph<'i>(Vec<(&'i TypedEquation<'i>, HashMap<Name, Span<'i>>)>);

impl<'i> Graph<'i> {
    pub fn new(equations: Vec<(&'i TypedEquation<'i>, HashMap<Name, Span<'i>>)>) -> Self {
        Self(equations)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn remove_dependency(&mut self, scheduled: &[SpannedName<'i>]) {
        for (_, dep) in &mut self.0 {
            for lvalue in scheduled {
                dep.remove(lvalue);
            }
        }
    }

    pub fn pop(&mut self) -> bool {
        for (i, (_, dep)) in self.0.iter().enumerate() {
            if dep.is_empty() {
                let scheduled = self.0.swap_remove(i).0;
                self.remove_dependency(scheduled.lvalues());
                return true;
            }
        }
        false
    }

    pub fn make_causality_error(&self, span: Span<'_>) -> Error {
        let err = Error::new("causality constraint violation", span);
        self.0.iter().fold(err, |err, (eq, dep)| {
            let dep_str = dep
                .iter()
                .map(|(d, _)| d.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            let err = err.hint(
                format!(
                    "this equation could not be scheduled because it still depends on {dep_str}"
                ),
                eq.span(),
            );

            let (first_dep, dep_span) = dep.iter().next().unwrap();
            if !eq
                .expr()
                .instant_dep(DependencyBuilder::new(&HashSet::new()))
                .build()
                .contains_key(first_dep)
            {
                err.hint(
                    "this reset condition must be evaluated before the guarded equations",
                    *dep_span,
                )
            } else {
                err
            }
        })
    }
}
