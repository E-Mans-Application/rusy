use derive_more::From;

use crate::ast::{
    BinOp, Ident, IdentKind, Literal, Name, UnOp, VarType,
    atomic::{Atom, AtomOrTuple},
};

#[derive(Clone, Debug, From, PartialEq)]
pub enum ImpExpr {
    #[from(forward)]
    Atom(Atom),
    /// op must not be `pre`
    UnOp(UnOp, Atom),
    /// op must not be `->` or `fby`
    BinOp(BinOp, AtomOrTuple, AtomOrTuple),
    /// Ident is the node state (NOT name!)
    NodeUpdate(Ident, AtomOrTuple),
    IfThenElse(Ident, Atom, Atom),
}

#[derive(Clone, Debug)]
pub enum Statement {
    Decl(Vec<(Ident, VarType)>, Option<ImpExpr>),
    Assign(Vec<(Ident, VarType)>, ImpExpr),
    NodeReset(Ident),
    IfThenElse {
        cond: Ident,
        if_true: Block,
        if_false: Block,
    },
}

#[derive(Clone, Debug)]
pub struct Block {
    pub statements: Vec<Statement>,
}

impl Block {
    pub fn new(statements: Vec<Statement>) -> Self {
        Self { statements }
    }

    pub fn empty() -> Self {
        Self::new(vec![])
    }
}

#[derive(Clone, Debug)]
pub struct NodeState {
    nodes: Vec<(Name, Ident)>,
    state: Vec<(Ident, VarType, Option<Literal>)>,
}

impl NodeState {
    pub fn new() -> Self {
        Self {
            nodes: vec![],
            state: vec![],
        }
    }

    pub fn from_parts(
        nodes: Vec<(Name, Ident)>,
        state: Vec<(Ident, VarType, Option<Literal>)>,
    ) -> Self {
        Self { nodes, state }
    }

    pub fn nodes(&self) -> &[(Name, Ident)] {
        &self.nodes
    }

    pub fn state_fields(&self) -> &[(Ident, VarType, Option<Literal>)] {
        &self.state
    }

    pub fn new_node(&mut self, name: Name) -> Ident {
        let ident = Ident::fresh(IdentKind::Node);
        self.nodes.push((name, ident));
        ident
    }

    pub fn new_state(&mut self, typ: VarType, init: Option<Literal>) -> Ident {
        let ident = Ident::fresh(IdentKind::State);
        self.attach_state(ident, typ, init);
        ident
    }

    pub fn attach_state(&mut self, name: Ident, typ: VarType, init: Option<Literal>) {
        assert_eq!(name.kind(), IdentKind::State);
        self.state.push((name, typ, init));
    }

    pub fn merge(&mut self, mut other: Self) {
        self.nodes.append(&mut other.nodes);
        self.state.append(&mut other.state);
    }
}

#[derive(Clone, Debug)]
pub struct NodeBody {
    step: Block,
    state: NodeState,
}

impl NodeBody {
    pub fn new(step: Block, state: NodeState) -> Self {
        Self { step, state }
    }

    pub fn step(&self) -> &Block {
        &self.step
    }

    pub fn state(&self) -> &NodeState {
        &self.state
    }
}

#[derive(Clone, Debug)]
pub struct ImpNode {
    name: Name,
    input: Vec<(Name, VarType)>,
    output: Vec<(Name, VarType)>,
    body: NodeBody,
}

impl ImpNode {
    pub fn new(
        name: Name,
        input: Vec<(Name, VarType)>,
        output: Vec<(Name, VarType)>,
        body: NodeBody,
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

    pub fn outputs(&self) -> &[(Name, VarType)] {
        &self.output
    }

    pub fn body(&self) -> &NodeBody {
        &self.body
    }
}

#[derive(Clone, Debug)]
pub struct ImpFile(Vec<ImpNode>);

impl ImpFile {
    pub fn new(nodes: Vec<ImpNode>) -> Self {
        Self(nodes)
    }

    pub fn nodes(&self) -> &[ImpNode] {
        &self.0
    }
}
