//! Conversion to imperative (but still language-agnostic) pseudo-code
//!
//! This consists of several passes:
//! - The first pass introduces distinction between local variables and state variables and
//!   converts flows to assignments
//! - Scoping:
//!   Introduces local variable declaration as close as possible to usage, and enforces initialization
//!   of local variables on all code paths (although the intermediary representation is language-agnostic, the
//!   target language is Rust, which is strict about variable initialization).
//! - Renaming:
//!   Gives unique names to automatically-generated idents and prefixes user-provided names so they don't conflict with
//!   keywords of the target language.
//!   This does NOT prefix node names, only variables.
//!   

use indexmap::IndexMap;

use crate::ast::{
    Clock, Ident, Literal, Name, VarType,
    atomic::{Atom, AtomOrTuple, AtomicExpr, AtomicFile, AtomicNode, Flow},
    imperative::{
        Block, IdentKind, ImpAtom, ImpAtomOrTuple, ImpExpr, ImpFile, ImpNode, NodeBody,
        NodeFieldType, Statement, Target,
    },
};

mod rename;
mod scoping;

#[derive(Debug, Clone)]
struct StateBuilder {
    inner: IndexMap<Ident, NodeFieldType>,
}

impl StateBuilder {
    fn new(node: &AtomicNode) -> Self {
        let mut inner = IndexMap::new();
        for flow in node.flows() {
            // FIXME
            // The state for "pre" has to be created before the "imperative" pass, but this could be done in a cleaner way
            if let AtomicExpr::Pre(init, _) = flow.expr() {
                assert_eq!(flow.lvalues().len(), 1);
                let (var, typ) = flow.lvalues()[0];
                inner.insert(var, NodeFieldType::State(typ, *init));
            }
        }
        Self { inner }
    }

    pub fn new_node(&mut self, name: Name) -> Ident {
        let ident = Ident::fresh();
        self.inner.insert(ident, NodeFieldType::Node(name));
        ident
    }

    pub fn new_field(&mut self, typ: VarType, init: Option<Literal>) -> Ident {
        let ident = Ident::fresh();
        self.inner.insert(ident, NodeFieldType::State(typ, init));
        ident
    }

    pub fn resolve(&self, ident: Ident) -> Target<Ident> {
        match self.inner.get(&ident) {
            Some(NodeFieldType::State(_, _)) => Target::state(ident),
            Some(NodeFieldType::Node(_)) => Target::node(ident),
            None => Target::variable(ident),
        }
    }

    pub fn build(self) -> IndexMap<Ident, NodeFieldType> {
        self.inner
    }

    pub fn make_reset_statements(&self, offset: usize) -> Block<Ident>
    where
        Ident: Eq + Copy,
    {
        let mut block = Block::empty();
        for (name, field) in &self.inner[offset..] {
            block.insert(field.make_reset_statement(*name));
        }

        block
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }
}

impl Ident {
    fn resolve(self, env: &StateBuilder) -> Target<Ident> {
        env.resolve(self)
    }
}

impl Atom<Ident> {
    fn resolve(self, env: &StateBuilder) -> ImpAtom<Ident> {
        match self {
            Self::Literal(lit) => ImpAtom::Literal(lit),
            Self::Ident(ident) => ImpAtom::Ident(ident.resolve(env)),
        }
    }
}

impl AtomOrTuple<Ident> {
    fn resolve(&self, env: &StateBuilder) -> ImpAtomOrTuple<Ident> {
        self.iter().copied().map(|atom| atom.resolve(env)).collect()
    }
}

impl AtomicExpr {
    fn to_imperative(&self, env: &mut StateBuilder) -> (ImpExpr<Ident>, Block<Ident>) {
        let mut block = Block::empty();
        let expr = match self {
            Self::Atom(atom) => ImpExpr::Atom(atom.resolve(env)),
            Self::Pre(_, atom) => atom.resolve(env).into(),
            Self::NodeApp(name, _, args) => {
                let state = env.new_node(*name);
                ImpExpr::NodeUpdate(state, args.resolve(env))
            }
            Self::UnOp(op, expr) => ImpExpr::UnOp(*op, expr.resolve(env)),
            Self::BinOp(op, lhs, rhs) => ImpExpr::BinOp(*op, lhs.resolve(env), rhs.resolve(env)),
            Self::Arrow(init, then) => {
                let state = env.new_field(VarType::Bool, Some(Literal::LitBool(true)));
                block.insert(Statement::Assign(
                    vec![(Target::state(state), VarType::Bool)],
                    ImpExpr::Atom(Literal::LitBool(false).into()),
                ));
                ImpExpr::IfThenElse(Target::state(state), init.resolve(env), then.resolve(env))
            }

            Self::Mux(cond, if_true, if_false) => ImpExpr::IfThenElse(
                cond.resolve(env),
                if_true.resolve(env),
                if_false.resolve(env),
            ),
        };
        (expr, block)
    }
}

impl Flow {
    fn to_imperative(&self, acc: &mut Block<Ident>, env: &mut StateBuilder) {
        let offset = env.len();
        let (expr, updates) = self.expr().to_imperative(env);

        if let Some(rst) = self.reset_condition() {
            let reset_stmts = env.make_reset_statements(offset);
            match rst {
                Atom::Literal(Literal::LitBool(true)) => acc.append(reset_stmts),
                Atom::Literal(Literal::LitBool(false)) => (),
                Atom::Literal(_) => unreachable!(),
                Atom::Ident(ident) => {
                    acc.insert(self.clock().guarded(
                        Statement::IfThenElse {
                            cond: ident.resolve(env),
                            if_true: reset_stmts,
                            if_false: Block::empty(),
                        },
                        env,
                    ));
                }
            }
        }
        let lvalues = self
            .lvalues()
            .iter()
            .map(|(var, typ)| (var.resolve(env), *typ))
            .collect::<Vec<_>>();
        let stmt = match expr {
            ImpExpr::IfThenElse(cond, if_true, if_false) => Statement::IfThenElse {
                cond,
                if_true: Block::new(vec![Statement::Assign(lvalues.clone(), if_true.into())]),
                if_false: Block::new(vec![Statement::Assign(lvalues, if_false.into())]),
            },
            expr => Statement::Assign(lvalues, expr),
        };

        acc.insert(self.clock().guarded(stmt, env));
        acc.append(updates);
    }
}

impl Clock {
    fn guarded(&self, stmt: Statement<Ident>, env: &mut StateBuilder) -> Statement<Ident> {
        if self.is_empty() {
            stmt
        } else {
            let (c, val) = self.last().unwrap();
            let c = Ident::Name(*c).resolve(env);
            let parent = self.parent().unwrap();

            let stmt = if *val {
                Statement::IfThenElse {
                    cond: c,
                    if_true: Block::new(vec![stmt]),
                    if_false: Block::empty(),
                }
            } else {
                Statement::IfThenElse {
                    cond: c,
                    if_true: Block::empty(),
                    if_false: Block::new(vec![stmt]),
                }
            };

            parent.guarded(stmt, env)
        }
    }
}

impl AtomicNode {
    fn to_imperative(&self) -> ImpNode<Ident> {
        let mut env = StateBuilder::new(self);
        let mut stmts = Block::empty();
        for flow in self.flows() {
            flow.to_imperative(&mut stmts, &mut env);
        }
        let outputs = self
            .outputs()
            .iter()
            .map(|(var, typ)| {
                let kind = if env.inner.contains_key(&Ident::Name(*var)) {
                    IdentKind::State
                } else {
                    IdentKind::Variable
                };
                (Target::new(*var, kind), *typ)
            })
            .collect::<Vec<_>>();

        // FIXME (see scoping.rs)
        let rets = outputs
            .iter()
            .filter(|(var, _)| var.kind() == IdentKind::Variable)
            .map(|(var, _)| var.name())
            .collect();
        stmts.returns = Some(rets);

        ImpNode::new(
            self.name(),
            self.inputs().to_vec(),
            outputs,
            NodeBody::new(stmts, env.build()),
        )
    }
}

impl AtomicFile {
    pub(super) fn to_imperative(&self) -> ImpFile<Name> {
        let file = ImpFile::new(self.nodes().iter().map(AtomicNode::to_imperative).collect());
        let file = file.scope();
        file.rename()
    }
}
