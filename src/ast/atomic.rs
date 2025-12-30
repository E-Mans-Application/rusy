use std::{
    collections::HashMap,
    ops::{Index, IndexMut, Range},
};

use derive_more::From;

use crate::{
    ast::{BinOp, Clock, ExprType, Ident, Literal, Name, UnOp, VarType},
    one_or_many,
    utils::IterOneOrMany,
};

#[derive(Clone, Copy, Debug, From, PartialEq)]
pub enum Atom {
    #[from]
    Literal(Literal),
    #[from(forward)]
    Ident(Ident),
}

one_or_many! {
    #[derive(Clone, Debug, From, PartialEq)]
    pub enum AtomOrTuple {
        #[from(forward)]
        Atom(Atom),
        #[from]
        Tuple(Vec<Atom>),
    }
}

impl<'a> IntoIterator for &'a AtomOrTuple {
    type IntoIter = std::slice::Iter<'a, Atom>;
    type Item = &'a Atom;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl IntoIterator for AtomOrTuple {
    type IntoIter = IterOneOrMany<Atom>;
    type Item = Atom;

    fn into_iter(self) -> Self::IntoIter {
        match self {
            Self::Atom(atom) => IterOneOrMany::one(atom),
            Self::Tuple(tuple) => IterOneOrMany::many(tuple),
        }
    }
}

#[derive(Clone, Debug, From, PartialEq)]
pub enum AtomicExpr {
    #[from(forward)]
    Atom(Atom),
    /// State update
    Pre(Ident),
    /// op must not be `pre`, this is handled by "Pre"
    UnOp(UnOp, Atom),
    /// op must not be `->` or `fby`, they are handled by "Arrow"
    BinOp(BinOp, AtomOrTuple, AtomOrTuple),
    Arrow(Atom, Atom),
    NodeApp(Name, ExprType, AtomOrTuple),
    Mux(Ident, Atom, Atom),
}

impl AtomicExpr {
    pub fn has_side_effects(&self) -> bool {
        false
    }

    pub fn is_resettable(&self) -> bool {
        matches!(self, Self::Arrow(_, _) | Self::NodeApp(_, _, _))
    }

    pub fn arity(&self) -> usize {
        match self {
            Self::NodeApp(_, typ, _) => typ.tuple_len(),
            _ => 1,
        }
    }
}

one_or_many! {
    #[derive(Clone, Debug, From, PartialEq)]
    pub enum AtomicExprList {
        #[from(forward)]
        Expr(AtomicExpr),
        #[from]
        List(Vec<AtomicExpr>),
    }
}
impl IntoIterator for AtomicExprList {
    type IntoIter = IterOneOrMany<AtomicExpr>;
    type Item = AtomicExpr;

    fn into_iter(self) -> Self::IntoIter {
        match self {
            Self::Expr(expr) => IterOneOrMany::one(expr),
            Self::List(list) => IterOneOrMany::many(list),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    variables: Vec<(Ident, VarType)>,
    expr: AtomicExpr,
    reset: Option<Atom>,
    clock: Clock,
}

impl Flow {
    pub fn new(variables: Vec<(Ident, VarType)>, expr: AtomicExpr, clock: &Clock) -> Self {
        assert_eq!(variables.len(), expr.arity());
        Self {
            variables,
            expr,
            reset: None,
            clock: clock.clone(),
        }
    }

    pub fn lvalues(&self) -> &[(Ident, VarType)] {
        &self.variables
    }

    pub fn expr(&self) -> &AtomicExpr {
        &self.expr
    }

    pub fn clock(&self) -> &Clock {
        &self.clock
    }

    pub fn reset_condition(&self) -> Option<Atom> {
        self.reset
    }

    pub fn with_reset_condition(self, condition: Atom) -> Self {
        if self.expr.is_resettable() {
            Self {
                reset: Some(condition),
                ..self
            }
        } else {
            self
        }
    }

    pub fn has_side_effects(&self) -> bool {
        self.expr.has_side_effects()
    }
}

#[derive(Clone, Debug)]
pub struct Flows {
    flows: Vec<Flow>,
    keys: HashMap<Ident, usize>,
}

impl Flows {
    pub fn new() -> Self {
        Self {
            flows: vec![],
            keys: HashMap::new(),
        }
    }

    pub fn insert(&mut self, flow: Flow) {
        let key = self.flows.len();
        for (lvalue, _) in flow.lvalues() {
            assert!(self.keys.insert(*lvalue, key).is_none());
        }
        self.flows.push(flow);
    }

    pub fn keys(&self) -> Range<usize> {
        0..self.len()
    }

    pub fn contains(&self, ident: Ident) -> bool {
        self.keys.contains_key(&ident)
    }

    pub fn get_key(&self, ident: Ident) -> usize {
        self.keys[&ident]
    }

    pub fn get_by_var(&self, ident: Ident) -> &Flow {
        &self.flows[self.get_key(ident)]
    }
    pub fn get_by_var_mut(&mut self, ident: Ident) -> &mut Flow {
        let key = self.get_key(ident);
        &mut self.flows[key]
    }

    pub fn len(&self) -> usize {
        self.flows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.flows.is_empty()
    }
    pub fn var_count(&self) -> usize {
        self.keys.len()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Flow> {
        self.into_iter()
    }
}

impl FromIterator<Flow> for Flows {
    fn from_iter<T: IntoIterator<Item = Flow>>(iter: T) -> Self {
        let mut this = Self::new();
        for flow in iter {
            this.insert(flow);
        }
        this
    }
}

impl<'a> IntoIterator for &'a Flows {
    type Item = &'a Flow;
    type IntoIter = std::slice::Iter<'a, Flow>;

    fn into_iter(self) -> Self::IntoIter {
        self.flows.iter()
    }
}

impl IntoIterator for Flows {
    type Item = Flow;
    type IntoIter = std::vec::IntoIter<Flow>;

    fn into_iter(self) -> Self::IntoIter {
        self.flows.into_iter()
    }
}

impl<R> Index<R> for Flows
where
    Vec<Flow>: Index<R>,
{
    type Output = <Vec<Flow> as Index<R>>::Output;

    fn index(&self, index: R) -> &Self::Output {
        &self.flows[index]
    }
}
impl<R> IndexMut<R> for Flows
where
    Vec<Flow>: IndexMut<R>,
{
    fn index_mut(&mut self, index: R) -> &mut Self::Output {
        &mut self.flows[index]
    }
}

#[derive(Clone, Debug)]
pub struct AtomicNode {
    name: Name,
    input: Vec<(Name, VarType)>,
    output: Vec<(Name, VarType)>,
    flows: Flows,
}

impl AtomicNode {
    pub fn new(
        name: Name,
        input: Vec<(Name, VarType)>,
        output: Vec<(Name, VarType)>,
        flows: Flows,
    ) -> Self {
        Self {
            name,
            input,
            output,
            flows,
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

    pub fn flows(&self) -> &Flows {
        &self.flows
    }
    pub fn flows_mut(&mut self) -> &mut Flows {
        &mut self.flows
    }
}

#[derive(Clone, Debug)]
pub struct AtomicFile(Vec<AtomicNode>);

impl AtomicFile {
    pub fn new(nodes: Vec<AtomicNode>) -> Self {
        Self(nodes)
    }

    pub fn nodes(&self) -> &[AtomicNode] {
        &self.0
    }
}
