//! Low intermediate representation (LIR) before code gen.
//! 
//! This is used in [`crate::transforms::imperative`]

use derive_more::From;
use indexmap::IndexMap;

use crate::ast::{
    BinOp, Literal, Name, UnOp, VarType,
    atomic::{Atom, AtomOrTuple},
};

pub type ImpAtom<Ident> = Atom<Target<Ident>>;
pub type ImpAtomOrTuple<Ident> = AtomOrTuple<Target<Ident>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum IdentKind {
    #[default]
    Variable,
    State,
    Node,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Target<Ident> {
    name: Ident,
    kind: IdentKind,
}

impl<Ident> Target<Ident> {
    pub fn new(name: Ident, kind: IdentKind) -> Self {
        Self { name, kind }
    }
    pub fn state(name: Ident) -> Self {
        Self::new(name, IdentKind::State)
    }
    pub fn node(name: Ident) -> Self {
        Self::new(name, IdentKind::Node)
    }
    pub fn variable(name: Ident) -> Self {
        Self::new(name, IdentKind::Variable)
    }

    pub fn name(&self) -> Ident
    where
        Ident: Copy,
    {
        self.name
    }
    pub fn kind(&self) -> IdentKind {
        self.kind
    }
}

#[derive(Clone, Debug, From, PartialEq)]
pub enum ImpExpr<Ident> {
    #[from(forward)]
    Atom(ImpAtom<Ident>),
    /// op must not be `pre`
    UnOp(UnOp, ImpAtom<Ident>),
    /// op must not be `->` or `fby`
    BinOp(BinOp, ImpAtomOrTuple<Ident>, ImpAtomOrTuple<Ident>),
    /// Ident is the node state (NOT name!)
    NodeUpdate(Ident, ImpAtomOrTuple<Ident>),
    IfThenElse(Target<Ident>, ImpAtom<Ident>, ImpAtom<Ident>),
}

#[derive(Clone, Debug)]
pub enum Statement<Ident> {
    Decl(Vec<(Ident, VarType)>, Option<ImpExpr<Ident>>),
    Assign(Vec<(Target<Ident>, VarType)>, ImpExpr<Ident>),
    NodeReset(Ident),
    IfThenElse {
        cond: Target<Ident>,
        if_true: Block<Ident>,
        if_false: Block<Ident>,
    },
    Noop,
}

#[derive(Clone, Debug)]
pub struct Block<Ident> {
    pub statements: Vec<Statement<Ident>>,
    // FIXME (hack, see "scoping.rs")
    pub returns: Option<Vec<Name>>,
}

impl<Ident> Block<Ident> {
    pub fn new(statements: Vec<Statement<Ident>>) -> Self {
        Self {
            statements,
            returns: None,
        }
    }

    pub fn empty() -> Self {
        Self::new(vec![])
    }

    pub fn insert(&mut self, statement: Statement<Ident>)
    where
        Ident: Eq,
    {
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
            (Statement::Noop, _) => (),
            (statement, _) => self.statements.push(statement),
        }
    }

    pub fn append(&mut self, other: Self)
    where
        Ident: Eq,
    {
        for stmt in other.statements {
            self.insert(stmt);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum NodeFieldType {
    Node(Name),
    State(VarType, Option<Literal>),
}

impl NodeFieldType {
    pub fn make_reset_statement<Ident>(self, name: Ident) -> Statement<Ident>
    where
        Ident: Eq,
    {
        match self {
            NodeFieldType::Node(_) => Statement::NodeReset(name),
            NodeFieldType::State(typ, Some(reset)) => {
                Statement::Assign(vec![(Target::state(name), typ)], reset.into())
            }
            NodeFieldType::State(_, None) => Statement::Noop,
        }
    }
}

#[derive(Clone, Debug)]
pub struct NodeBody<Ident> {
    step: Block<Ident>,
    state: IndexMap<Ident, NodeFieldType>,
}

impl<Ident> NodeBody<Ident> {
    pub fn new(step: Block<Ident>, state: IndexMap<Ident, NodeFieldType>) -> Self {
        Self { step, state }
    }

    pub fn step(&self) -> &Block<Ident> {
        &self.step
    }

    pub fn state(&self) -> &IndexMap<Ident, NodeFieldType> {
        &self.state
    }

    pub fn make_reset_statements(&self) -> Block<Ident>
    where
        Ident: Eq + Copy,
    {
        let mut block = Block::empty();
        for (name, field) in self.state() {
            block.insert(field.make_reset_statement(*name));
        }

        block
    }
}

#[derive(Clone, Debug)]
pub struct ImpNode<Ident> {
    name: Name,
    input: Vec<(Name, VarType)>,
    output: Vec<(Target<Name>, VarType)>,
    body: NodeBody<Ident>,
}

impl<Ident> ImpNode<Ident> {
    pub fn new(
        name: Name,
        input: Vec<(Name, VarType)>,
        output: Vec<(Target<Name>, VarType)>,
        body: NodeBody<Ident>,
    ) -> Self {
        Self {
            name,
            input,
            output,
            body,
        }
    }

    pub fn name(&self) -> Name {
        self.name
    }

    pub fn inputs(&self) -> &[(Name, VarType)] {
        &self.input
    }

    pub fn outputs(&self) -> &[(Target<Name>, VarType)] {
        &self.output
    }

    pub fn body(&self) -> &NodeBody<Ident> {
        &self.body
    }
}

#[derive(Clone, Debug)]
pub struct ImpFile<Ident>(Vec<ImpNode<Ident>>);

impl<Ident> ImpFile<Ident> {
    pub fn new(nodes: Vec<ImpNode<Ident>>) -> Self {
        Self(nodes)
    }

    pub fn nodes(&self) -> &[ImpNode<Ident>] {
        &self.0
    }
}
