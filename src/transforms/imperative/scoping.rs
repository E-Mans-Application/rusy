use std::collections::{HashMap, HashSet};

use crate::{
    ast::{
        Ident, IdentKind, Literal, VarType,
        imperative::{Block, ImpExpr, ImpFile, ImpNode, NodeBody, Statement},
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

impl ImpExpr {
    pub(super) fn dependencies(&self) -> Dependencies {
        let mut deps = Dependencies::new();
        match self {
            Self::Atom(atom) => deps.insert_atom(*atom),
            Self::NodeUpdate(_, args) => {
                for arg in args {
                    deps.insert_atom(*arg);
                }
            }
            Self::UnOp(_, expr) => deps.insert_atom(*expr),
            Self::BinOp(_, lhs, rhs) => {
                for atom in lhs {
                    deps.insert_atom(*atom);
                }
                for atom in rhs {
                    deps.insert_atom(*atom);
                }
            }
            Self::IfThenElse(cond, if_true, if_false) => {
                deps.insert(*cond);
                deps.insert_atom(*if_true);
                deps.insert_atom(*if_false);
            }
        }
        deps
    }
}

struct AnalyzeResult {
    new_block: Block,
    live: HashSet<Ident>,
    types: HashMap<Ident, VarType>,
}

impl Block {
    fn scope(&self, live_after: &HashSet<Ident>) -> AnalyzeResult {
        let mut new_stmts = Vec::with_capacity(self.statements.len());
        let mut live_within = live_after.clone();
        let mut types = HashMap::new();

        for stmt in self.statements.iter().rev() {
            match stmt {
                Statement::Assign(names, expr) => {
                    let mut decls = vec![];
                    for (var, typ) in names {
                        if var.kind() == IdentKind::Variable {
                            live_within.remove(var);
                            if !live_after.contains(var) {
                                decls.push((*var, *typ));
                            }
                            types.insert(*var, *typ);
                        }
                    }
                    for dep in expr.dependencies() {
                        if dep.kind() == IdentKind::Variable {
                            live_within.insert(dep);
                        }
                    }

                    if decls.len() == names.len() {
                        new_stmts.push(Statement::Decl(decls, Some(expr.clone())));
                    } else {
                        new_stmts.push(Statement::Decl(decls, None));
                        new_stmts.push(Statement::Assign(names.clone(), expr.clone()));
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
                            let dummy_assign =
                                Statement::Assign(vec![(*var, typ)], typ.default_value().into());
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
                Statement::NodeReset(_) => (),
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

impl ImpNode {
    fn scope(&self) -> Self {
        let live = HashSet::from_iter(self.outputs().iter().map(|(var, _)| Ident::variable(*var)));

        let AnalyzeResult {
            new_block, live, ..
        } = self.body().step().scope(&live);
        assert!(live.is_empty());

        Self::new(
            self.name(),
            self.inputs().to_vec(),
            self.outputs().to_vec(),
            NodeBody::new(new_block, self.body().state().clone()),
        )
    }
}

impl ImpFile {
    pub(super) fn scope(&self) -> Self {
        Self::new(self.nodes().iter().map(ImpNode::scope).collect())
    }
}
