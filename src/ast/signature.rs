use crate::ast::{Span, Spannable, SpannedName, Var, VarType};

/// The argument as it appears in public node signatures.
/// 
/// Note that clock annotations currently cannot appear in signatures.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Arg<'i> {
    name: SpannedName<'i>,
    typ: VarType,
}

impl<'i> Arg<'i> {
    pub fn new(name: SpannedName<'i>, typ: VarType) -> Self {
        Self { name, typ }
    }

    pub fn name(&self) -> SpannedName<'i> {
        self.name
    }

    pub fn typ(&self) -> VarType {
        self.typ
    }
}

impl<'i> From<&Var<'i>> for Arg<'i> {
    fn from(value: &Var<'i>) -> Self {
        Self::new(value.name, value.typ)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeSignature<'i> {
    name: SpannedName<'i>,
    params: Vec<Arg<'i>>,
    returns: Vec<Arg<'i>>,
}

impl<'i> NodeSignature<'i> {
    pub fn new(name: SpannedName<'i>, params: Vec<Arg<'i>>, returns: Vec<Arg<'i>>) -> Self {
        Self {
            name,
            params,
            returns,
        }
    }

    pub fn name(&self) -> SpannedName<'i> {
        self.name
    }

    pub fn span(&self) -> Span<'i> {
        self.name.span()
    }

    pub fn input_args(&self) -> &[Arg<'i>] {
        &self.params
    }

    pub fn output_args(&self) -> &[Arg<'i>] {
        &self.returns
    }
}
