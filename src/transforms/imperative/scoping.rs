use std::collections::{HashMap, HashSet};

use crate::{
    ast::{
        Ident, Literal, VarType,
        imperative::{
            Block, IdentKind, ImpAtom, ImpExpr, ImpFile, ImpNode, NodeBody, Statement, Target,
        },
    },
    transforms::Dependencies,
};

impl VarType {
    pub fn default_value(&self) -> Literal {
        match self {
            Self::Bool => Literal::LitBool(true),
            Self::Float => Literal::LitFloat(0.),
            Self::Int => Literal::LitInt(0),
        }
    }
}

impl Dependencies {
    fn insert_target(&mut self, target: Target<Ident>) {
        if target.kind() == IdentKind::Variable {
            self.insert(target.name());
        }
    }

    fn insert_imp_atom(&mut self, atom: ImpAtom<Ident>) {
        if let ImpAtom::Ident(ident) = atom {
            self.insert_target(ident);
        }
    }
}

impl ImpExpr<Ident> {
    pub(super) fn dependencies(&self) -> Dependencies {
        let mut deps = Dependencies::new();
        match self {
            Self::Atom(atom) => deps.insert_imp_atom(*atom),
            Self::NodeUpdate(_, args) => {
                for arg in args {
                    deps.insert_imp_atom(*arg);
                }
            }
            Self::UnOp(_, expr) => deps.insert_imp_atom(*expr),
            Self::BinOp(_, lhs, rhs) => {
                for atom in lhs {
                    deps.insert_imp_atom(*atom);
                }
                for atom in rhs {
                    deps.insert_imp_atom(*atom);
                }
            }
            Self::IfThenElse(cond, if_true, if_false) => {
                deps.insert_target(*cond);
                deps.insert_imp_atom(*if_true);
                deps.insert_imp_atom(*if_false);
            }
        }
        deps
    }
}

struct AnalyzeResult {
    new_block: Block<Ident>,
    live: HashSet<Ident>,
    types: HashMap<Ident, VarType>,
}

impl Block<Ident> {
    fn scope(&self, live_after: &HashSet<Ident>) -> AnalyzeResult {
        let mut new_stmts = Vec::with_capacity(self.statements.len());
        let mut live_within = live_after.clone();
        let mut types = HashMap::new();

        // FIXME hack to force outputs to be defined in the local scope
        if let Some(ret) = &self.returns {
            for dep in ret {
                live_within.insert(Ident::Name(*dep));
            }
        }

        for stmt in self.statements.iter().rev() {
            match stmt {
                Statement::Assign(names, expr) => {
                    let mut decls = vec![];
                    for (var, typ) in names {
                        if var.kind() == IdentKind::Variable {
                            let var_name = var.name();
                            live_within.remove(&var_name);
                            if !live_after.contains(&var_name) {
                                decls.push((var_name, *typ));
                            }
                            types.insert(var_name, *typ);
                        }
                    }
                    for dep in expr.dependencies() {
                        live_within.insert(dep);
                    }

                    if decls.len() == names.len() {
                        new_stmts.push(Statement::Decl(decls, Some(expr.clone())));
                    } else {
                        new_stmts.push(Statement::Assign(names.clone(), expr.clone()));
                        new_stmts.push(Statement::Decl(decls, None));
                    }
                }

                Statement::IfThenElse {
                    cond,
                    if_true,
                    if_false,
                } => {
                    let mut analyse_if_true = if_true.scope(&live_within);
                    let mut analyse_if_false = if_false.scope(&live_within);

                    types.extend(analyse_if_true.types);
                    types.extend(analyse_if_false.types);

                    let new_vars = analyse_if_true
                        .live
                        .union(&analyse_if_false.live)
                        .filter(|v| !live_within.contains(v))
                        .collect::<Vec<_>>();

                    let mut decls = vec![];
                    for var in live_within.difference(live_after) {
                        let assigned_in_true = !analyse_if_true.live.contains(var);
                        let assigned_in_false = !analyse_if_false.live.contains(var);

                        if assigned_in_true || assigned_in_false {
                            let typ = types[var];
                            let dummy_assign = Statement::Assign(
                                vec![(Target::variable(*var), typ)],
                                typ.default_value().into(),
                            );
                            if !assigned_in_false {
                                analyse_if_false.new_block.insert(dummy_assign);
                            } else if !assigned_in_true {
                                analyse_if_true.new_block.insert(dummy_assign);
                            }
                            decls.push((*var, typ));
                        }
                    }
                    new_stmts.push(Statement::IfThenElse {
                        cond: *cond,
                        if_true: analyse_if_true.new_block,
                        if_false: analyse_if_false.new_block,
                    });
                    if !decls.is_empty() {
                        for (var, _) in &decls {
                            live_within.remove(var);
                        }
                        new_stmts.push(Statement::Decl(decls, None));
                    }
                    live_within.extend(new_vars);
                }
                Statement::NodeReset(n) => new_stmts.push(Statement::NodeReset(*n)),
                Statement::Noop => (),
                Statement::Decl(_, _) => unreachable!(),
            }
        }

        new_stmts.reverse();
        AnalyzeResult {
            new_block: Self::new(new_stmts),
            live: live_within,
            types,
        }
    }
}

impl ImpNode<Ident> {
    fn scope(&self) -> Self {
        let AnalyzeResult { new_block, .. } = self.body().step().scope(&HashSet::new());

        Self::new(
            self.name(),
            self.inputs().to_vec(),
            self.outputs().to_vec(),
            NodeBody::new(new_block, self.body().state().clone()),
        )
    }
}

impl ImpFile<Ident> {
    pub(super) fn scope(&self) -> Self {
        Self::new(self.nodes().iter().map(ImpNode::scope).collect())
    }
}
