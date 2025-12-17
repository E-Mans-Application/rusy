use crate::{
    Error,
    ast::{
        Clock, ExprType, Ident, NodeSignature, Span, SpannedIdent, TypedEquation, TypedExpr,
        TypedExprVariant, TypedFile, TypedNode, Var, VarType,
    },
    error::Result,
    utils::EnvHashMap,
};

struct ClockingEnv<'i> {
    vars: EnvHashMap<Ident, Var<'i>>,
}

impl<'i> ClockingEnv<'i> {
    pub fn new() -> Self {
        Self {
            vars: EnvHashMap::new(),
        }
    }

    pub fn add_vars(self, vars: impl IntoIterator<Item = Var<'i>>) -> Self {
        let vars = vars
            .into_iter()
            .try_fold(self.vars, |vars, var| {
                vars.with((**var.name()).clone(), var, |_| {
                    unreachable!("clock checking must be run after type checking")
                })
            })
            .unwrap();
        Self { vars, ..self }
    }

    pub fn find_var(&self, name: &SpannedIdent<'_>) -> Result<&Var<'i>> {
        self.vars
            .get(name)
            .ok_or_else(|| Error::unbound_variable(name))
    }
}

impl<'i> TypedExpr<'i> {
    fn check_clock(&self, env: &ClockingEnv<'i>) -> Result<Clock<'i>> {
        match self.variant() {
            TypedExprVariant::Lit(_) => Ok(Clock::Literal),
            TypedExprVariant::Ident(ident) => ident.clock(env).cloned(),
            TypedExprVariant::IfThenElse(cond, if_true, if_false) => {
                let cond_clock = cond.check_clock(env)?;
                let clock = if_true.unify_clock(env, &cond_clock, cond.span())?;
                let clock = if_false.unify_clock(env, &clock, cond.span())?;

                Ok(clock)
            }

            TypedExprVariant::BuiltinCall(_, _, exprs)
            | TypedExprVariant::NodeApp(_, exprs)
            | TypedExprVariant::Tuple(exprs) => {
                if let Some((head, tail)) = exprs.split_first() {
                    let clock = head.check_clock(env)?;
                    tail.iter()
                        .try_fold(clock, |acc, arg| arg.unify_clock(env, &acc, head.span()))
                } else {
                    Ok(Clock::Base)
                }
            }
            TypedExprVariant::When(value, clock_id, expr) => {
                let var_clock = clock_id.clock(env)?;
                let expr_clock = expr.unify_clock(env, var_clock, clock_id.span())?;

                Ok(expr_clock.subclock(*value, clock_id.clone()))
            }
            TypedExprVariant::UnOp(_op, expr) => expr.check_clock(env),
            TypedExprVariant::BinOp(_op, lhs, rhs) => {
                let lhs_clock = lhs.check_clock(env)?;
                let clock = rhs.unify_clock(env, &lhs_clock, lhs.span())?;

                Ok(clock)
            }
        }
    }

    fn unify_clock(
        &self,
        env: &ClockingEnv<'i>,
        expected: &Clock<'i>,
        span: Span<'_>,
    ) -> Result<Clock<'i>> {
        let actual = self.check_clock(env)?;
        match expected.unify(&actual) {
            Some(clock) => Ok(clock),
            None => Err(Error::new(
                format!(
                    "this expression has clock `{actual}` but was expected to have clock `{expected}`"
                ),
                self.span(),
            )
            .hint(
                "the expression above should have the same clock as that one",
                span,
            )),
        }
    }
}

impl<'i> TypedEquation<'i> {
    fn check_clock(&self, env: &ClockingEnv<'i>) -> Result<()> {
        match self.expr().variant() {
            TypedExprVariant::Tuple(tuple) => {
                assert_eq!(self.lvalues().len(), tuple.len());
                for (lvalue, expr) in std::iter::zip(self.lvalues(), tuple) {
                    let clock = lvalue.clock(env)?;
                    expr.unify_clock(env, clock, lvalue.span())?;
                }
                Ok(())
            }
            _ => {           
                let clock = self.expr().check_clock(env)?;
                for lvalue in self.lvalues() {
                    let lvalue_clock = lvalue.clock(env)?;
                    if clock.unify(lvalue_clock).is_none() {
                        return Err(Error::new(
                            format!(
                                "this expression has clock `{clock}` and cannot be assigned to variable `{lvalue}`, which has clock `{lvalue_clock}`"
                            ),
                            self.expr().span(),
                        ));
                    }
                }

                Ok(())
            }
        }
    }
}

impl<'i> Var<'i> {
    fn check_clock(&mut self, env: &ClockingEnv<'i>) -> Result<()> {
        let clock = self.expand_clock(env, EnvHashMap::new())?;
        *self.clock_mut() = clock;
        Ok(())
    }

    fn expand_clock(
        &self,
        env: &ClockingEnv<'i>,
        graph: EnvHashMap<Ident, ()>,
    ) -> Result<Clock<'i>> {
        match self.clock() {
            Clock::SubClock { value, clock, .. } => {
                let var = env.find_var(&clock)?;
                ExprType::from(var.typ()).check_type(&VarType::Bool.into(), clock.span())?;

                let graph = graph.with((**self.name()).clone(), (), |()| {
                    Error::new(
                        format!(
                            "loop detected in the clock dependencies for variable `{}`",
                            self.name()
                        ),
                        self.span(),
                    )
                })?;
                let parent = var.expand_clock(env, graph)?;
                Ok(parent.subclock(*value, clock.clone()))
            }
            clock => Ok(clock.clone()),
        }
    }
}

impl<'i> SpannedIdent<'i> {
    fn clock<'a>(&self, env: &'a ClockingEnv<'i>) -> Result<&'a Clock<'i>> {
        env.find_var(self).map(Var::clock)
    }
}

impl<'i> NodeSignature<'i> {
    fn make_env<'env>(&self) -> Result<ClockingEnv<'i>> {
        if let Some(arg) = self.input_args().iter().find(|var| !var.clock().is_base()) {
            return Err(Error::new(
                "input arguments on different clocks are currently not supported",
                arg.span(),
            ));
        }
        if let Some(arg) = self.output_args().iter().find(|var| !var.clock().is_base()) {
            return Err(Error::new(
                "downsampled output arguments are currently not supported",
                arg.span(),
            ));
        }

        let env = ClockingEnv::new();
        let env = env.add_vars(self.input_args().iter().chain(self.output_args()).cloned());
        Ok(env)
    }
}

impl<'i> TypedNode<'i> {
    pub fn check_clock(&mut self) -> Result<()> {
        let env = self.signature().make_env()?;
        let env = env.add_vars(self.local_vars().iter().cloned());

        for var in self.local_vars_mut() {
            var.check_clock(&env)?;
        }

        for equation in self.equations() {
            equation.check_clock(&env)?;
        }
        Ok(())
    }
}

impl<'i> TypedFile<'i> {
    pub fn check_clock(&mut self) -> Result<()> {
        for node in self.nodes_mut() {
            node.check_clock()?;
        }
        Ok(())
    }
}
