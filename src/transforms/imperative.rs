use crate::ast::{
    Clock, Ident, IdentKind, Literal, VarType,
    atomic::{Atom, AtomicExpr, AtomicFile, AtomicNode, Flow},
    imperative::{Block, ImpExpr, ImpFile, ImpNode, NodeBody, NodeState, Statement},
};

mod rename;
mod scoping;

impl Block {
    pub(super) fn insert(&mut self, statement: Statement) {
        match (statement, self.statements.last_mut()) {
            (
                Statement::IfThenElse {
                    cond: c1,
                    if_true: t1,
                    if_false: f1,
                },
                Some(Statement::IfThenElse {
                    cond: c2,
                    if_true: t2,
                    if_false: f2,
                }),
            ) if c1 == *c2 => {
                t2.append(t1);
                f2.append(f1);
            }
            (statement, _) => self.statements.push(statement),
        }
    }

    pub(super) fn append(&mut self, other: Self) {
        for stmt in other.statements {
            self.insert(stmt);
        }
    }
}

impl NodeState {
    pub fn make_reset_statements(&self) -> Block {
        let mut block = Block::empty();
        for (_, node) in self.nodes() {
            block.insert(Statement::NodeReset(*node));
        }
        for (name, typ, reset) in self.state_fields() {
            if let Some(reset) = reset {
                block.insert(Statement::Assign(vec![(*name, *typ)], (*reset).into()));
            }
        }

        block
    }
}

impl AtomicExpr {
    fn to_imperative(&self, env: &mut NodeState) -> ImpExpr {
        match self {
            Self::Atom(atom) => ImpExpr::Atom(*atom),
            Self::Pre(atom) => Atom::Ident(*atom).into(),
            Self::NodeApp(name, _, args) => {
                let state = env.new_node(*name);
                ImpExpr::NodeUpdate(state, args.clone())
            }
            Self::UnOp(op, expr) => ImpExpr::UnOp(*op, *expr),
            Self::BinOp(op, lhs, rhs) => ImpExpr::BinOp(*op, lhs.clone(), rhs.clone()),
            Self::Arrow(init, then) => {
                let state = env.new_state(VarType::Bool, Some(Literal::LitBool(true)));
                ImpExpr::IfThenElse(state, *init, *then)
            }
            Self::Mux(cond, if_true, if_false) => ImpExpr::IfThenElse(*cond, *if_true, *if_false),
        }
    }
}

impl Flow {
    fn to_imperative(&self, acc: &mut Block, env: &mut NodeState) {
        // FIXME
        // The state for "pre" has to be created before the "imperative" pass, but this could be done in a cleaner way
        for (var, typ) in self.lvalues() {
            if var.kind() == IdentKind::State {
                env.attach_state(*var, *typ, None);
            }
        }

        let mut subenv = NodeState::new();
        let expr = self.expr().to_imperative(&mut subenv);

        if let Some(rst) = self.reset_condition() {
            match rst {
                Atom::Literal(Literal::LitBool(true)) => acc.append(subenv.make_reset_statements()),
                Atom::Literal(Literal::LitBool(false)) => (),
                Atom::Literal(_) => unreachable!(),
                Atom::Ident(ident) => {
                    acc.insert(self.clock().guarded(Statement::IfThenElse {
                        cond: ident,
                        if_true: subenv.make_reset_statements(),
                        if_false: Block::empty(),
                    }));
                }
            }
        }
        let stmt = match expr {
            ImpExpr::IfThenElse(cond, if_true, if_false) => Statement::IfThenElse {
                cond,
                if_true: Block::new(vec![Statement::Assign(
                    self.lvalues().to_vec(),
                    if_true.into(),
                )]),
                if_false: Block::new(vec![Statement::Assign(
                    self.lvalues().to_vec(),
                    if_false.into(),
                )]),
            },
            expr => Statement::Assign(self.lvalues().to_vec(), expr),
        };

        env.merge(subenv);
        acc.insert(self.clock().guarded(stmt));
    }
}

impl Clock {
    fn guarded(&self, stmt: Statement) -> Statement {
        if self.is_empty() {
            stmt
        } else {
            let (c, val) = self.last().unwrap();
            let parent = self.parent().unwrap();

            let stmt = if *val {
                Statement::IfThenElse {
                    cond: Ident::variable(*c),
                    if_true: Block::new(vec![stmt]),
                    if_false: Block::empty(),
                }
            } else {
                Statement::IfThenElse {
                    cond: Ident::variable(*c),
                    if_true: Block::empty(),
                    if_false: Block::new(vec![stmt]),
                }
            };

            parent.guarded(stmt)
        }
    }
}

impl AtomicNode {
    fn to_imperative(&self) -> ImpNode {
        let mut env = NodeState::new();
        let mut stmts = Block::empty();
        for flow in self.flows() {
            flow.to_imperative(&mut stmts, &mut env);
        }
        ImpNode::new(
            self.name(),
            self.inputs().to_vec(),
            self.outputs().to_vec(),
            NodeBody::new(stmts, env),
        )
    }
}

impl AtomicFile {
    pub(super) fn to_imperative(&self) -> ImpFile {
        let file = ImpFile::new(self.nodes().iter().map(AtomicNode::to_imperative).collect());
        let file = file.scope();
        let file = file.rename();
        file
    }
}
