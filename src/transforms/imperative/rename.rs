use std::collections::HashMap;

use crate::ast::{
    Ident, IdentKind,
    atomic::{Atom, AtomOrTuple},
    imperative::{Block, ImpExpr, ImpFile, ImpNode, NodeBody, NodeState, Statement},
};

struct IdentSet {
    nodes: HashMap<u32, usize>,
    variables: HashMap<u32, usize>,
    state: HashMap<u32, usize>,
}

impl IdentSet {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            variables: HashMap::new(),
            state: HashMap::new(),
        }
    }

    fn resolve_id(id: u32, map: &mut HashMap<u32, usize>) -> usize {
        let l = map.len();
        *map.entry(id).or_insert(l)
    }

    pub fn resolve(&mut self, ident: Ident) -> Ident {
        match ident {
            Ident::Name(name, IdentKind::Variable) => Ident::variable(format!("v_{name}").into()),
            Ident::Generated(id, IdentKind::Variable) => {
                let id = Self::resolve_id(id, &mut self.variables);
                Ident::variable(format!("tmp_{id}").into())
            }
            Ident::Name(_, _) => unreachable!("already renamed"),
            Ident::Generated(id, IdentKind::Node) => {
                let id = Self::resolve_id(id, &mut self.nodes);
                Ident::Name(format!("n_{id}").into(), IdentKind::Node)
            }
            Ident::Generated(id, IdentKind::State) => {
                let id = Self::resolve_id(id, &mut self.state);
                Ident::Name(format!("s_{id}").into(), IdentKind::State)
            }
        }
    }
}

impl Ident {
    fn rename(self, set: &mut IdentSet) -> Self {
        set.resolve(self)
    }
}

impl Atom {
    fn rename(self, set: &mut IdentSet) -> Self {
        match self {
            Self::Literal(lit) => Self::Literal(lit),
            Self::Ident(ident) => Self::Ident(ident.rename(set)),
        }
    }
}

impl AtomOrTuple {
    fn rename(&self, set: &mut IdentSet) -> Self {
        self.iter().map(|atom| atom.rename(set)).collect()
    }
}

impl ImpExpr {
    fn rename(&self, set: &mut IdentSet) -> Self {
        match self {
            Self::Atom(atom) => atom.rename(set).into(),
            Self::NodeUpdate(state, args) => Self::NodeUpdate(state.rename(set), args.rename(set)),
            Self::UnOp(op, expr) => Self::UnOp(*op, expr.rename(set)),
            Self::BinOp(op, lhs, rhs) => Self::BinOp(*op, lhs.rename(set), rhs.rename(set)),
            Self::IfThenElse(cond, if_true, if_false) => {
                Self::IfThenElse(cond.rename(set), if_true.rename(set), if_false.rename(set))
            }
        }
    }
}

impl Statement {
    fn rename(&self, set: &mut IdentSet) -> Self {
        match self {
            Self::Decl(vars, init) => {
                let vars = vars
                    .iter()
                    .map(|(var, typ)| (var.rename(set), *typ))
                    .collect();
                let init = init.as_ref().map(|expr| expr.rename(set));

                Self::Decl(vars, init)
            }
            Self::Assign(vars, expr) => {
                let vars = vars
                    .iter()
                    .map(|(var, typ)| (var.rename(set), *typ))
                    .collect();
                Self::Assign(vars, expr.rename(set))
            }
            Self::NodeReset(state) => Self::NodeReset(state.rename(set)),
            Self::IfThenElse {
                cond,
                if_true,
                if_false,
            } => {
                let cond = cond.rename(set);
                let if_true = if_true.rename(set);
                let if_false = if_false.rename(set);

                Self::IfThenElse {
                    cond,
                    if_true,
                    if_false,
                }
            }
        }
    }
}

impl Block {
    fn rename(&self, set: &mut IdentSet) -> Self {
        Self::new(
            self.statements
                .iter()
                .map(|stmt| stmt.rename(set))
                .collect(),
        )
    }
}

impl NodeState {
    fn rename(&self, set: &mut IdentSet) -> Self {
        let nodes = self
            .nodes()
            .iter()
            .map(|(name, state)| {
                let name = match Ident::variable(*name).rename(set) {
                    Ident::Name(name, IdentKind::Variable) => name,
                    _ => unreachable!(),
                };
                (name, state.rename(set))
            })
            .collect();

        let state = self
            .state_fields()
            .iter()
            .map(|(name, typ, init)| (name.rename(set), *typ, *init))
            .collect();

        Self::from_parts(nodes, state)
    }
}

impl NodeBody {
    fn rename(&self, set: &mut IdentSet) -> Self {
        let state = self.state().rename(set);
        let step = self.step().rename(set);
        Self::new(step, state)
    }
}

impl ImpNode {
    fn rename(&self) -> Self {
        Self::new(
            self.name(),
            self.inputs().to_vec(),
            self.outputs().to_vec(),
            self.body().rename(&mut IdentSet::new()),
        )
    }
}

impl ImpFile {
    pub(super) fn rename(&self) -> Self {
        Self::new(self.nodes().iter().map(ImpNode::rename).collect())
    }
}
