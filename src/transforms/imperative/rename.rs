use std::collections::HashMap;

use indexmap::IndexMap;

use crate::ast::{
    Ident, Name,
    imperative::{
        Block, IdentKind, ImpAtom, ImpAtomOrTuple, ImpExpr, ImpFile, ImpNode, NodeBody,
        NodeFieldType, Statement, Target,
    },
};

struct IdentSet {
    names: HashMap<Target<Ident>, Name>,
    node_counter: usize,
    state_counter: usize,
    var_counter: usize,
}

impl IdentSet {
    pub fn new() -> Self {
        Self {
            names: HashMap::new(),
            node_counter: 0,
            state_counter: 0,
            var_counter: 0,
        }
    }

    pub fn resolve(&mut self, ident: Ident, kind: IdentKind) -> Name {
        if let Some(name) = self.names.get(&Target::new(ident, kind)) {
            return *name;
        }

        let name = match kind {
            IdentKind::Variable => match ident {
                Ident::Name(name) => name.prefixed_var_name(),
                Ident::Generated(_) => {
                    self.var_counter += 1;

                    format!("tmp_{}", self.var_counter - 1).into()
                }
            },
            IdentKind::State => match ident {
                Ident::Name(name) => format!("mem_{name}").into(),
                Ident::Generated(_) => {
                    self.state_counter += 1;
                    format!("s_{}", self.state_counter - 1).into()
                }
            },
            IdentKind::Node => match ident {
                Ident::Name(_) => unreachable!(),
                Ident::Generated(_) => {
                    self.node_counter += 1;
                    format!("n_{}", self.node_counter - 1).into()
                }
            },
        };

        self.names.insert(Target::new(ident, kind), name);
        name
    }
}

impl Name {
    pub fn prefixed_var_name(self) -> Self {
        format!("v_{self}").into()
    }
}

impl Ident {
    fn rename(self, kind: IdentKind, set: &mut IdentSet) -> Name {
        set.resolve(self, kind)
    }
}

impl Target<Ident> {
    fn rename(self, set: &mut IdentSet) -> Target<Name> {
        let new_name = set.resolve(self.name(), self.kind());
        Target::new(new_name, self.kind())
    }
}

impl ImpAtom<Ident> {
    fn rename(self, set: &mut IdentSet) -> ImpAtom<Name> {
        match self {
            Self::Literal(lit) => ImpAtom::Literal(lit),
            Self::Ident(ident) => ImpAtom::Ident(ident.rename(set)),
        }
    }
}

impl ImpAtomOrTuple<Ident> {
    fn rename(&self, set: &mut IdentSet) -> ImpAtomOrTuple<Name> {
        self.iter().map(|atom| atom.rename(set)).collect()
    }
}

impl ImpExpr<Ident> {
    fn rename(&self, set: &mut IdentSet) -> ImpExpr<Name> {
        match self {
            Self::Atom(atom) => atom.rename(set).into(),
            Self::NodeUpdate(state, args) => {
                ImpExpr::NodeUpdate(state.rename(IdentKind::Node, set), args.rename(set))
            }
            Self::UnOp(op, expr) => ImpExpr::UnOp(*op, expr.rename(set)),
            Self::BinOp(op, lhs, rhs) => ImpExpr::BinOp(*op, lhs.rename(set), rhs.rename(set)),
            Self::IfThenElse(cond, if_true, if_false) => {
                ImpExpr::IfThenElse(cond.rename(set), if_true.rename(set), if_false.rename(set))
            }
        }
    }
}

impl Statement<Ident> {
    fn rename(&self, set: &mut IdentSet) -> Statement<Name> {
        match self {
            Self::Decl(vars, init) => {
                let vars = vars
                    .iter()
                    .map(|(var, typ)| (var.rename(IdentKind::Variable, set), *typ))
                    .collect();
                let init = init.as_ref().map(|expr| expr.rename(set));

                Statement::Decl(vars, init)
            }
            Self::Assign(vars, expr) => {
                let vars = vars
                    .iter()
                    .map(|(var, typ)| (var.rename(set), *typ))
                    .collect();
                Statement::Assign(vars, expr.rename(set))
            }
            Self::NodeReset(state) => Statement::NodeReset(state.rename(IdentKind::Node, set)),
            Self::IfThenElse {
                cond,
                if_true,
                if_false,
            } => {
                let cond = cond.rename(set);
                let if_true = if_true.rename(set);
                let if_false = if_false.rename(set);

                Statement::IfThenElse {
                    cond,
                    if_true,
                    if_false,
                }
            }
            Self::Noop => Statement::Noop,
        }
    }
}

impl Block<Ident> {
    fn rename(&self, set: &mut IdentSet) -> Block<Name> {
        Block::new(
            self.statements
                .iter()
                .map(|stmt| stmt.rename(set))
                .collect(),
        )
    }
}

impl NodeBody<Ident> {
    fn rename_state(&self, set: &mut IdentSet) -> IndexMap<Name, NodeFieldType> {
        self.state()
            .iter()
            .map(|(name, field)| match field {
                NodeFieldType::Node(_) => (name.rename(IdentKind::Node, set), *field),
                NodeFieldType::State(_, _) => (name.rename(IdentKind::State, set), *field),
            })
            .collect()
    }
    fn rename(&self, set: &mut IdentSet) -> NodeBody<Name> {
        let state = self.rename_state(set);
        let step = self.step().rename(set);
        NodeBody::new(step, state)
    }
}

impl ImpNode<Ident> {
    fn rename(&self) -> ImpNode<Name> {
        let mut set = IdentSet::new();

        let inputs = self
            .inputs()
            .iter()
            .map(|(arg, typ)| {
                (
                    Ident::Name(*arg).rename(IdentKind::Variable, &mut set),
                    *typ,
                )
            })
            .collect();

        let outputs = self
            .outputs()
            .iter()
            .map(|(var, typ)| {
                (
                    Target::new(Ident::Name(var.name()), var.kind()).rename(&mut set),
                    *typ,
                )
            })
            .collect();

        ImpNode::new(self.name(), inputs, outputs, self.body().rename(&mut set))
    }
}

impl ImpFile<Ident> {
    pub(super) fn rename(&self) -> ImpFile<Name> {
        ImpFile::new(self.nodes().iter().map(ImpNode::rename).collect())
    }
}
