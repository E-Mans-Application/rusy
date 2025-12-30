use std::collections::HashMap;

use crate::{
    Error,
    ast::{
        Clock, ClockAnnotation, ClockVar, ClockedEquation, ClockedExpr, ClockedExprKind,
        ClockedFile, ClockedNode, ClockedNodeItem, ClockedVar, Expr, ExprKind, Name, NodeItem,
        Span, Spannable, TypedEquation, TypedExpr, TypedFile, TypedNode, TypedNodeItem, Var,
    },
    error::Result,
};

#[derive(Clone, Debug)]
struct ClockingEnv {
    vars: HashMap<Name, ClockVar>,
    constraints: HashMap<u64, ClockVar>,
}

impl ClockingEnv {
    pub fn new() -> Self {
        Self {
            vars: HashMap::new(),
            constraints: HashMap::new(),
        }
    }

    pub fn unify_clocks(&mut self, clock1: &ClockVar, clock2: &ClockVar) -> Option<ClockVar> {
        let clock1 = self.find_repr(clock1);
        let clock2 = self.find_repr(clock2);

        if clock1.root() == clock2.root() {
            return (clock1.tail() == clock2.tail()).then(|| clock1.clone());
        }

        match (clock1.root(), clock2.root()) {
            (None, Some(id)) => {
                let prefix = clock1.unification_prefix(&clock2)?;
                self.constraints.insert(id, prefix);
                Some(clock1)
            }
            (Some(id), None) => {
                let prefix = clock2.unification_prefix(&clock1)?;
                self.constraints.insert(id, prefix);
                Some(clock2)
            }
            (Some(id1), Some(id2)) => {
                if clock1.tail() == clock2.tail() {
                    // Avoids cycles 'a -> 'b -> 'a
                    if id1 < id2 {
                        let prefix = clock2.unification_prefix(&clock1).unwrap();
                        self.constraints.insert(id1, prefix);
                        Some(clock2)
                    } else {
                        let prefix = clock1.unification_prefix(&clock2).unwrap();
                        self.constraints.insert(id2, prefix);
                        Some(clock1)
                    }
                } else if let Some(prefix) = clock1.unification_prefix(&clock2) {
                    self.constraints.insert(id2, prefix);
                    Some(clock1)
                } else {
                    let prefix = clock2.unification_prefix(&clock1)?;
                    self.constraints.insert(id1, prefix);
                    Some(clock2)
                }
            }
            _ => None,
        }
    }

    pub fn resolve_clock(&mut self, clock: &ClockVar) -> Clock {
        let clock = self.find_repr(clock);
        assert!(clock.root().is_none(), "incomplete clocking");
        Clock::from(clock.tail().clone())
    }

    pub fn find_repr(&mut self, clock: &ClockVar) -> ClockVar {
        if let Some(root) = clock.root() {
            if let Some(constr) = self.constraints.get(&root).cloned() {
                let root_repr = self.find_repr(&constr);
                if root_repr != constr {
                    self.constraints.insert(root, root_repr.clone());
                }
                return clock.replace_root(&root_repr);
            }
        }
        clock.clone()
    }

    pub fn add_var(&mut self, var: &Var<'_>) {
        self.vars.insert(*var.name(), var.clock_annotation().into());
    }

    pub fn clock_of(&self, name: Name) -> ClockVar {
        self.vars
            .get(&name)
            .cloned()
            .expect("unboud variable should not happen at this point")
    }
}

impl<'i> ClockedExprKind<'i, ClockVar> {
    fn check_clock(&self, env: &mut ClockingEnv) -> Result<ClockVar> {
        match self {
            ExprKind::Lit(_) => Ok(ClockVar::fresh_clock()),
            ExprKind::Ident(ident) => Ok(ident.clock(env)),
            ExprKind::IfThenElse(cond, if_true, if_false) => {
                let cond_clock = cond.clock();
                let clock = if_true.unify_clock(env, &cond_clock, cond.span())?;
                if_false.unify_clock(env, &clock, cond.span())
            }
            ExprKind::NodeApp(_, exprs) | ExprKind::Tuple(exprs) => {
                if let Some((head, tail)) = exprs.split_first() {
                    let clock = head.clock();
                    tail.iter().try_fold(clock.clone(), |acc, arg| {
                        arg.unify_clock(env, &acc, head.span())
                    })
                } else {
                    Ok(ClockVar::base())
                }
            }
            ExprKind::Merge(clock, if_true, if_false) => {
                let base_clock = clock.clock(env);
                if_true.unify_clock(env, &base_clock.subclock(**clock, true), clock.span())?;
                if_false.unify_clock(env, &base_clock.subclock(**clock, false), clock.span())?;
                Ok(base_clock.clone())
            }
            ExprKind::When(value, clock_id, expr) => {
                let var_clock = clock_id.clock(env);
                let expr_clock = expr.unify_clock(env, &var_clock, clock_id.span())?;

                Ok(expr_clock.subclock(**clock_id, *value))
            }
            ExprKind::UnOp(_op, expr) => Ok(expr.clock().clone()),
            ExprKind::BinOp(_op, lhs, rhs) => {
                let lhs_clock = lhs.clock();
                let clock = rhs.unify_clock(env, lhs_clock, lhs.span())?;

                Ok(clock)
            }
        }
    }
}

impl<'i> TypedExpr<'i> {
    fn clocked(&self, env: &mut ClockingEnv) -> Result<ClockedExpr<'i, ClockVar>> {
        let variant = self.kind().map(|expr| expr.clocked(env))?;
        let clock = variant.check_clock(env)?;

        Ok(ClockedExpr::new(
            variant,
            self.typ().clone(),
            clock,
            self.span(),
        ))
    }
}

impl<'i> ClockedExpr<'i, ClockVar> {
    fn unify_clock(
        &self,
        env: &mut ClockingEnv,
        expected: &ClockVar,
        span: Span<'_>,
    ) -> Result<ClockVar> {
        match env.unify_clocks(expected, self.clock()) {
            Some(clock) => Ok(clock),
            None => {
                let clock = env.find_repr(self.clock());
                let expected = env.find_repr(expected);
                Err(Error::new(
                format!(
                    "this expression has clock `{}` but was expected to have clock `{expected}`",
                    clock
                ),
                self.span(),
            )
            .hint("the clock requirement originates from here", span))
            }
        }
    }

    fn freeze_clocks(&self, env: &mut ClockingEnv) -> ClockedExpr<'i> {
        let kind = self.kind().map(|expr| Ok(expr.freeze_clocks(env))).unwrap();
        let clock = env.resolve_clock(self.clock());

        ClockedExpr::new(kind, self.typ().clone(), clock, self.span())
    }
}

impl<'i> TypedEquation<'i> {
    fn clocked(&self, env: &mut ClockingEnv) -> Result<ClockedEquation<'i>> {
        let expr = self.expr().clocked(env)?;
        let clock = expr.clock();

        for lvalue in self.lvalues() {
            let lvalue_clock = lvalue.clock(env);
            if env.unify_clocks(&clock, &lvalue_clock).is_none() {
                let clock = env.find_repr(clock);
                let lvalue_clock = env.find_repr(&lvalue_clock);
                return Err(Error::new(
                    format!(
                        "this expression has clock `{clock}` and cannot be assigned to variable `{lvalue}`, which has clock `{lvalue_clock}`"
                    ),
                    self.expr().span(),
                ));
            }
        }

        // We can freeze clocks here because variables have explicit clocks
        // If we were to use clock inference for variables as well (like Heptagon) we would need to do this when
        // all the equations are clocked
        let expr = expr.freeze_clocks(env);

        Ok(ClockedEquation::new(
            self.lvalues().to_vec(),
            expr,
            self.span(),
        ))
    }
}

impl<'i> TypedNodeItem<'i> {
    fn clocked(&self, env: &mut ClockingEnv) -> Result<ClockedNodeItem<'i>> {
        match self {
            Self::Equation(equation) => equation.clocked(env).map(ClockedNodeItem::Equation),
            Self::ResetBlock { body, condition } => {
                let condition = condition.clocked(env)?;
                let body = body
                    .iter()
                    .map(|item| {
                        let item = item.clocked(env)?;
                        condition.unify_clock(env, &item.clock().into(), item.span())?;
                        Ok(item)
                    })
                    .collect::<Result<_>>()?;

                let condition_clock = env.find_repr(condition.clock());
                // HACK: force full determination of clock if reset block is empty
                env.unify_clocks(
                    &condition_clock,
                    &condition_clock.replace_root(&ClockVar::base()),
                )
                .unwrap();
                let condition = condition.freeze_clocks(env);
                Ok(ClockedNodeItem::ResetBlock { body, condition })
            }
        }
    }
}

impl<'i, Clock> ClockedNodeItem<'i, Clock> {
    fn clock(&self) -> &Clock {
        match self {
            Self::Equation(equation) => equation.expr().clock(),
            Self::ResetBlock { condition, .. } => condition.clock(),
        }
    }
}

impl<'i, Expr> NodeItem<'i, Expr>
where
    Expr: Spannable<'i>,
{
    pub fn span(&self) -> Span<'i> {
        match self {
            Self::Equation(eq) => eq.span(),
            Self::ResetBlock { condition, .. } => condition.span(),
        }
    }
}

impl<'i> Var<'i> {
    fn check_clock(&self, env: &mut ClockingEnv) -> Result<ClockVar> {
        match self.expand_clock(env) {
            Some(clock) => Ok(clock),
            None => Err(Error::new(
                format!(
                    "loop detected in the clock dependencies for variable `{}`",
                    self.name()
                ),
                self.span(),
            )),
        }
    }

    fn expand_clock(&self, env: &mut ClockingEnv) -> Option<ClockVar> {
        let my_clock = env.clock_of(*self.name());
        match self.clock_annotation() {
            Some(ClockAnnotation { value, clock }) => {
                let parent_clock = env.clock_of(*clock);
                let exp_clock = parent_clock.subclock(*clock, value);
                env.unify_clocks(&my_clock, &exp_clock)
            }
            None => env.unify_clocks(&my_clock, &ClockVar::base()),
        }
    }
}

impl Name {
    fn clock(self, env: &ClockingEnv) -> ClockVar {
        env.clock_of(self)
    }
}

impl<'i> TypedNode<'i> {
    fn clocked(&self) -> Result<ClockedNode<'i>> {
        self.check_signature()?;

        let mut env = ClockingEnv::new();
        for var in std::iter::chain(self.input_args(), self.output_args()).chain(self.local_vars())
        {
            env.add_var(var);
        }

        let input_args = self
            .input_args()
            .iter()
            .map(|param| param.with_clock(Clock::base()))
            .collect();
        let output_args = self
            .output_args()
            .iter()
            .map(|param| param.with_clock(Clock::base()))
            .collect();

        let local_vars = self.clocked_local_vars(&mut env)?;
        let body = self
            .body()
            .iter()
            .map(|item| item.clocked(&mut env))
            .collect::<Result<_>>()?;

        Ok(ClockedNode::new(
            self.name(),
            input_args,
            output_args,
            local_vars,
            body,
        ))
    }

    fn check_signature(&self) -> Result<()> {
        for var in self.input_args() {
            if var.clock_annotation().is_some() {
                return Err(Error::new(
                    "input arguments on different clocks are currently not supported",
                    var.span(),
                ));
            }
        }
        for var in self.output_args() {
            if var.clock_annotation().is_some() {
                return Err(Error::new(
                    "downsampled output arguments are currently not supported",
                    var.span(),
                ));
            }
        }
        Ok(())
    }

    fn clocked_local_vars(&self, env: &mut ClockingEnv) -> Result<Vec<ClockedVar<'i>>> {
        for var in self.local_vars() {
            var.check_clock(env)?;
        }
        Ok(self
            .local_vars()
            .iter()
            .map(|var| {
                let clock = env.resolve_clock(&env.clock_of(*var.name()));
                var.with_clock(clock)
            })
            .collect())
    }
}

impl<'i> TypedFile<'i> {
    pub(super) fn clocked(&self) -> Result<ClockedFile<'i>> {
        let nodes = self
            .nodes()
            .iter()
            .map(|node| node.clocked())
            .collect::<Result<_>>()?;
        Ok(ClockedFile::new(nodes))
    }
}
