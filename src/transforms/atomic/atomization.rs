use crate::{
    ast::{
        BinOp, Clock, ClockedEquation, ClockedExpr, ClockedExprKind, ClockedFile, ClockedNode,
        ClockedNodeItem, ExprType, Ident, Literal, UnOp, VarType,
        atomic::{AtomicExpr, AtomicExprList, AtomicFile, AtomicNode, Flow, Flows},
    },
    transforms::atomic::{Atom, AtomOrTuple},
};

#[derive(Clone, Debug)]
struct Env {
    flows: Flows,
}

impl Env {
    pub fn new() -> Self {
        Self {
            flows: Flows::new(),
        }
    }

    pub fn add(&mut self, flow: Flow) {
        self.flows.insert(flow);
    }

    pub fn into_flows(self) -> Flows {
        self.flows
    }
}

impl Atom {
    fn pre(self) -> AtomicExpr {
        match self {
            Self::Ident(ident) => AtomicExpr::Pre(None, Atom::Ident(ident)),
            _ => AtomicExpr::Atom(self),
        }
    }
}

impl AtomOrTuple {
    pub fn unwrap(self) -> Atom {
        match self {
            Self::Atom(atom) => atom,
            _ => unreachable!("ill typed: atomic type should reduce to an atom"),
        }
    }
}

impl AtomicExpr {
    fn into_atom(self, env: &mut Env, typ: &ExprType, clock: &Clock) -> AtomOrTuple {
        match self {
            Self::Atom(atom) => atom.into(),
            expr => {
                let idents = std::iter::repeat_with(Ident::fresh)
                    .zip(typ)
                    .collect::<Vec<_>>();
                let atoms = idents
                    .iter()
                    .copied()
                    .map(|(n, _)| Atom::Ident(n))
                    .collect();
                env.add(Flow::new(idents, expr, clock));
                atoms
            }
        }
    }
}

impl AtomicExprList {
    fn into_atoms(self, env: &mut Env, typ: &ExprType, clock: &Clock) -> AtomOrTuple {
        match self {
            Self::Expr(expr) => expr.into_atom(env, typ, clock),
            Self::List(lst) => lst
                .into_iter()
                .flat_map(|expr| expr.into_atom(env, typ, clock))
                .collect(),
        }
    }
}

impl ClockedExpr<'_> {
    fn to_atom(&self, env: &mut Env) -> AtomOrTuple {
        match self.kind() {
            ClockedExprKind::When(_, _, expr) => expr.to_atom(env),
            _ => {
                let expr = self.atomize(env);
                expr.into_atoms(env, self.typ(), self.clock())
            }
        }
    }

    fn atomize(&self, env: &mut Env) -> AtomicExprList {
        match self.kind() {
            ClockedExprKind::Lit(lit) => Atom::Literal(*lit).into(),
            ClockedExprKind::Ident(ident) => Atom::Ident((**ident).into()).into(),
            ClockedExprKind::When(_, _, expr) => expr.atomize(env),
            ClockedExprKind::IfThenElse(cond, if_true, if_false) => {
                let atom_cond = cond.to_atom(env);
                match atom_cond.unwrap() {
                    Atom::Literal(Literal::LitBool(true)) => {
                        // Note that we currently don't have expressions with externally observable side effects.
                        // As a result, the flows created for `if_false` will be eliminated in the optimization pass.
                        // We still process `if_false` so the atomization logic does not depend on whether or not `if_false`
                        // contains observable side effects.
                        let _ = if_false.to_atom(env);
                        if_true.atomize(env)
                    }
                    Atom::Literal(Literal::LitBool(false)) => {
                        let _ = if_true.to_atom(env);
                        if_false.atomize(env)
                    }
                    Atom::Literal(_) => unreachable!(),
                    Atom::Ident(cond) => atomize_mux(env, cond, if_true, if_false),
                }
            }
            ClockedExprKind::Merge(clock, if_true, if_false) => {
                atomize_mux(env, Ident::Name(**clock), if_true, if_false)
            }
            ClockedExprKind::UnOp(op, expr) if **op == UnOp::Pre => {
                let atom_or_tuple = expr.to_atom(env);
                atom_or_tuple.into_iter().map(|atom| atom.pre()).collect()
            }
            ClockedExprKind::UnOp(op, expr) => {
                let atom = expr.to_atom(env);
                AtomicExpr::UnOp(**op, atom.unwrap()).into()
            }
            ClockedExprKind::BinOp(op, lhs, rhs) if **op == BinOp::Fby => {
                let atom_lhs = lhs.to_atom(env);
                let atom_rhs = rhs.to_atom(env);

                std::iter::zip(atom_lhs, std::iter::zip(atom_rhs, rhs.typ()))
                    .map(|(l, (r, ty))| match l {
                        Atom::Literal(init) => {
                            let p = AtomicExpr::Pre(Some(init), r)
                                .into_atom(env, &ty.into(), rhs.clock())
                                .unwrap();
                            AtomicExpr::Atom(p)
                        }
                        _ => {
                            let r = r.pre().into_atom(env, &ty.into(), rhs.clock()).unwrap();
                            AtomicExpr::Arrow(l, r)
                        }
                    })
                    .collect()
            }
            ClockedExprKind::BinOp(op, lhs, rhs) if **op == BinOp::Arrow => {
                let atom_lhs = lhs.to_atom(env);
                let atom_rhs = rhs.to_atom(env);

                std::iter::zip(atom_lhs, atom_rhs)
                    .map(|(l, r)| AtomicExpr::Arrow(l, r))
                    .collect()
            }
            ClockedExprKind::BinOp(op, lhs, rhs) => {
                let atom_lhs = lhs.to_atom(env);
                let atom_rhs = rhs.to_atom(env);
                AtomicExpr::BinOp(**op, atom_lhs, atom_rhs).into()
            }
            ClockedExprKind::NodeApp(node, args) => {
                let flat_args = args.iter().flat_map(|expr| expr.to_atom(env)).collect();
                AtomicExpr::NodeApp(**node, self.typ().clone(), flat_args).into()
            }
            ClockedExprKind::Tuple(tuple) => {
                let atoms = tuple.iter().flat_map(|expr| expr.atomize(env)).collect();
                AtomicExprList::List(atoms)
            }
        }
    }
}

fn atomize_mux(
    env: &mut Env,
    cond: Ident,
    if_true: &ClockedExpr<'_>,
    if_false: &ClockedExpr<'_>,
) -> AtomicExprList {
    let atom_if_true = if_true.to_atom(env);
    let atom_if_false = if_false.to_atom(env);
    std::iter::zip(atom_if_true, atom_if_false)
        .map(|(l, r)| AtomicExpr::Mux(cond, l, r))
        .collect()
}

impl ClockedEquation<'_> {
    fn atomize(&self, mut env: Env) -> Env {
        let clock = self.expr().clock();
        let expr = self.expr().atomize(&mut env);

        let mut lvalues = self
            .lvalues()
            .iter()
            .map(|val| Ident::Name(**val))
            .zip(self.expr().typ());
        match expr {
            AtomicExprList::Expr(expr) => {
                let idents = lvalues.collect::<Vec<_>>();
                assert_eq!(idents.len(), self.lvalues().len());
                env.add(Flow::new(idents, expr, clock));
            }
            AtomicExprList::List(list) => {
                for expr in list {
                    let vars = lvalues.by_ref().take(expr.arity()).collect::<Vec<_>>();
                    env.add(Flow::new(vars, expr, clock));
                }
                assert_eq!(lvalues.next(), None);
            }
        }
        env
    }
}

impl ClockedNodeItem<'_> {
    fn atomize(&self, mut env: Env, reset_cond: Option<&Atom>) -> Env {
        match self {
            Self::Equation(equation) => {
                let sub_env = equation.atomize(Env::new());
                if let Some(atom) = reset_cond {
                    for flow in sub_env.into_flows() {
                        env.add(flow.with_reset_condition(*atom));
                    }
                } else {
                    for flow in sub_env.into_flows() {
                        env.add(flow);
                    }
                }
            }
            Self::ResetBlock { body, condition } => {
                let atoms = condition.to_atom(&mut env);
                let atom = atoms.unwrap();

                let atom = if let Some(cond) = reset_cond {
                    let atoms = AtomicExpr::BinOp(BinOp::Or, (*cond).into(), atom.into())
                        .into_atom(&mut env, &VarType::Bool.into(), condition.clock());
                    atoms.unwrap()
                } else {
                    atom
                };

                env = body
                    .iter()
                    .fold(env, |env, item| item.atomize(env, Some(&atom)));
            }
        }
        env
    }
}

impl ClockedNode<'_> {
    fn atomize(&self) -> AtomicNode {
        let env = self
            .body()
            .iter()
            .fold(Env::new(), |env, item| item.atomize(env, None));
        let flows = env.into_flows();

        AtomicNode::new(
            *self.name(),
            self.input_args()
                .iter()
                .map(|var| (*var.name(), var.typ()))
                .collect(),
            self.output_args()
                .iter()
                .map(|var| (*var.name(), var.typ()))
                .collect(),
            flows,
        )
    }
}

impl ClockedFile<'_> {
    pub(super) fn atomize(&self) -> AtomicFile {
        AtomicFile::new(self.nodes().iter().map(ClockedNode::atomize).collect())
    }
}
