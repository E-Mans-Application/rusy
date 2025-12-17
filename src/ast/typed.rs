use std::{borrow::Cow, fmt::Display, rc::Rc};

use derive_where::derive_where;
use proc_macro2::TokenStream;

use crate::{
    ast::{BinOp, Ident, Literal, NodeSignature, Span, SpannedIdent, UnOp, Var, VarType},
    error::{Error, Result},
    pretty::DisplayList,
};

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum ExprType {
    Base(VarType),
    Tuple(Rc<[ExprType]>),
}

impl ExprType {
    pub fn check_type(&self, expected: &ExprType, span: Span<'_>) -> Result<()> {
        if self == expected {
            Ok(())
        } else if self.is_numeric() && expected.is_numeric() {
            Err(Error::wrong_type(expected, self, span)
                .hint("consider using `real_of_int` or `int_of_real`", span))
        } else {
            Err(Error::wrong_type(expected, self, span))
        }
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, Self::Base(VarType::Float | VarType::Int))
    }

    pub fn is_tuple(&self) -> bool {
        matches!(self, Self::Tuple(_))
    }

    pub fn tuple_len(&self) -> usize {
        match self {
            Self::Tuple(tuple) => tuple.len(),
            _ => 1,
        }
    }
}

impl From<VarType> for ExprType {
    fn from(value: VarType) -> Self {
        Self::Base(value)
    }
}
impl From<&VarType> for ExprType {
    fn from(value: &VarType) -> Self {
        Self::from(*value)
    }
}
impl From<&[VarType]> for ExprType {
    fn from(value: &[VarType]) -> Self {
        value.iter().collect()
    }
}
impl From<Vec<VarType>> for ExprType {
    fn from(value: Vec<VarType>) -> Self {
        (&value[..]).into()
    }
}
impl FromIterator<Self> for ExprType {
    fn from_iter<T: IntoIterator<Item = Self>>(iter: T) -> Self {
        let types = iter.into_iter().collect::<Rc<_>>();
        if types.len() == 1 {
            types[0].clone()
        } else {
            Self::Tuple(types)
        }
    }
}

impl<'i> FromIterator<&'i VarType> for ExprType {
    fn from_iter<T: IntoIterator<Item = &'i VarType>>(iter: T) -> Self {
        Self::from_iter(iter.into_iter().copied())
    }
}
impl FromIterator<VarType> for ExprType {
    fn from_iter<T: IntoIterator<Item = VarType>>(iter: T) -> Self {
        Self::from_iter(iter.into_iter().map(Self::Base))
    }
}

impl Display for ExprType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Base(var) => write!(f, "{var}"),
            Self::Tuple(types) => {
                write!(
                    f,
                    "({})",
                    DisplayList {
                        values: types,
                        sep: "*"
                    }
                )?;
                write!(f, ")")?;
                Ok(())
            }
        }
    }
}

pub type BuiltinBody = for<'i> fn(&[TokenStream]) -> TokenStream;

#[derive(Clone, Debug)]
#[derive_where(Hash, PartialEq, Eq)]
pub struct BuiltinFunction {
    name: Ident,
    input_types: Rc<[VarType]>,
    output_type: ExprType,
    #[derive_where(skip)]
    body: BuiltinBody,
}

impl BuiltinFunction {
    pub fn new(
        name: Ident,
        input_types: Rc<[VarType]>,
        output_type: ExprType,
        body: BuiltinBody,
    ) -> Self {
        Self {
            name,
            input_types,
            output_type,
            body,
        }
    }

    pub fn name(&self) -> &Ident {
        &self.name
    }

    pub fn input_types(&self) -> &[VarType] {
        &self.input_types
    }

    pub fn output_type(&self) -> &ExprType {
        &self.output_type
    }

    pub fn body(&self) -> BuiltinBody {
        self.body
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum Function<'i> {
    Builtin(BuiltinFunction),
    Node(NodeSignature<'i>),
}

impl<'i> Function<'i> {
    pub fn name(&self) -> &Ident {
        match self {
            Self::Builtin(builtin) => builtin.name(),
            Self::Node(node) => node.name(),
        }
    }

    pub fn input_types(&self) -> Cow<'_, [VarType]> {
        match self {
            Self::Builtin(builtin) => Cow::Borrowed(builtin.input_types()),
            Self::Node(node) => Cow::Owned(node.input_types()),
        }
    }

    pub fn output_type(&self) -> ExprType {
        match self {
            Self::Builtin(builtin) => builtin.output_type().clone(),
            Self::Node(node) => node.output_types().into_iter().collect(),
        }
    }

    pub fn span_or_placeholder(&self) -> Span<'i> {
        match self {
            Self::Builtin(_) => Span::new("{BUILTIN}", 0, 9).unwrap(),
            Self::Node(node) => node.span(),
        }
    }

    pub fn is_builtin(&self) -> bool {
        matches!(self, Self::Builtin(_))
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub enum TypedExprVariant<'i> {
    Lit(Literal),
    Ident(SpannedIdent<'i>),
    NodeApp(SpannedIdent<'i>, Vec<TypedExpr<'i>>),
    BuiltinCall(
        SpannedIdent<'i>,
        #[derive_where(skip)] BuiltinBody,
        Vec<TypedExpr<'i>>,
    ),
    IfThenElse(Box<TypedExpr<'i>>, Box<TypedExpr<'i>>, Box<TypedExpr<'i>>),
    When(bool, SpannedIdent<'i>, Box<TypedExpr<'i>>),
    UnOp(UnOp, Box<TypedExpr<'i>>),
    BinOp(BinOp, Box<TypedExpr<'i>>, Box<TypedExpr<'i>>),
    Tuple(Vec<TypedExpr<'i>>),
}

impl<'i> TypedExprVariant<'i> {
    pub fn un_op(op: UnOp, expr: TypedExpr<'i>) -> Self {
        Self::UnOp(op, Box::new(expr))
    }
    pub fn bin_op(op: BinOp, lhs: TypedExpr<'i>, rhs: TypedExpr<'i>) -> Self {
        Self::BinOp(op, Box::new(lhs), Box::new(rhs))
    }
    pub fn if_then_else(
        cond: TypedExpr<'i>,
        if_true: TypedExpr<'i>,
        if_false: TypedExpr<'i>,
    ) -> Self {
        Self::IfThenElse(Box::new(cond), Box::new(if_true), Box::new(if_false))
    }
    pub fn when(value: bool, clock: SpannedIdent<'i>, expr: TypedExpr<'i>) -> Self {
        Self::When(value, clock, Box::new(expr))
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct TypedExpr<'i> {
    variant: TypedExprVariant<'i>,
    typ: ExprType,
    #[derive_where(skip)]
    span: Span<'i>,
}

impl<'i> TypedExpr<'i> {
    pub fn new(variant: TypedExprVariant<'i>, typ: ExprType, span: Span<'i>) -> Self {
        Self { variant, typ, span }
    }

    pub fn variant(&self) -> &TypedExprVariant<'i> {
        &self.variant
    }

    pub fn typ(&self) -> &ExprType {
        &self.typ
    }

    pub fn span(&self) -> Span<'i> {
        self.span
    }

    pub fn check_type(&self, expected: &ExprType) -> Result<()> {
        self.typ
            .check_type(expected, self.span)
            .map_err(|err| match (self.variant(), expected) {
                (TypedExprVariant::Tuple(tuple), ExprType::Tuple(expected_types))
                    if tuple.len() == expected_types.len() =>
                {
                    std::iter::zip(tuple, &**expected_types).fold(err, |err, (l, r)| {
                        if l.typ() != r {
                            err.hint(format!("this expression should have type `{r}"), l.span())
                        } else {
                            err
                        }
                    })
                }
                _ => err,
            })
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(TypedExprVariant<'i>, ExprType, Span<'i>) -> U,
    {
        f(self.variant, self.typ, self.span)
    }
}

#[derive(Clone, Debug)]
#[derive_where(PartialEq)]
pub struct TypedEquation<'i> {
    lvalues: Vec<SpannedIdent<'i>>,
    expr: TypedExpr<'i>,
    reset_every: Vec<TypedExpr<'i>>,
    #[derive_where(skip)]
    span: Span<'i>,
}

impl<'i> TypedEquation<'i> {
    pub fn new(
        lvalues: Vec<SpannedIdent<'i>>,
        expr: TypedExpr<'i>,
        reset_every: Vec<TypedExpr<'i>>,
        span: Span<'i>,
    ) -> Self {
        Self {
            lvalues,
            expr,
            reset_every,
            span,
        }
    }

    pub fn lvalues(&self) -> &[SpannedIdent<'i>] {
        &self.lvalues
    }

    pub fn expr(&self) -> &TypedExpr<'i> {
        &self.expr
    }

    pub fn reset_every(&self) -> &[TypedExpr<'i>] {
        &self.reset_every
    }

    pub fn span(&self) -> Span<'i> {
        self.span
    }

    pub fn reset_on(mut self, expr: TypedExpr<'i>) -> Self {
        self.reset_every.push(expr);
        self
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(Vec<SpannedIdent<'i>>, TypedExpr<'i>, Vec<TypedExpr<'i>>, Span<'i>) -> U,
    {
        f(self.lvalues, self.expr, self.reset_every, self.span)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypedNode<'i> {
    signature: NodeSignature<'i>,
    local_vars: Vec<Var<'i>>,
    equations: Vec<TypedEquation<'i>>,
}

impl<'i> TypedNode<'i> {
    pub fn new(
        signature: NodeSignature<'i>,
        local_vars: Vec<Var<'i>>,
        equations: Vec<TypedEquation<'i>>,
    ) -> Self {
        Self {
            signature,
            local_vars,
            equations,
        }
    }

    pub fn signature(&self) -> &NodeSignature<'i> {
        &self.signature
    }

    pub fn name(&self) -> &Ident {
        self.signature.name()
    }

    pub fn span(&self) -> Span<'i> {
        self.signature.span()
    }

    pub fn input_args(&self) -> &[Var<'i>] {
        self.signature.input_args()
    }
    pub fn output_args(&self) -> &[Var<'i>] {
        self.signature.output_args()
    }
    pub fn local_vars(&self) -> &[Var<'i>] {
        &self.local_vars
    }
    pub fn local_vars_mut(&mut self) -> &mut [Var<'i>] {
        &mut self.local_vars
    }

    pub fn equations(&self) -> &[TypedEquation<'i>] {
        &self.equations
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(NodeSignature<'i>, Vec<Var<'i>>, Vec<TypedEquation<'i>>) -> U,
    {
        f(self.signature, self.local_vars, self.equations)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypedFile<'i> {
    nodes: Vec<TypedNode<'i>>,
}

impl<'i> TypedFile<'i> {
    pub fn new(nodes: Vec<TypedNode<'i>>) -> Self {
        Self { nodes }
    }

    pub fn nodes(&self) -> &[TypedNode<'i>] {
        &self.nodes
    }

    pub fn nodes_mut(&mut self) -> &mut [TypedNode<'i>] {
        &mut self.nodes
    }

    pub fn map<F, U>(self, f: F) -> U
    where
        F: FnOnce(Vec<TypedNode<'i>>) -> U,
    {
        f(self.nodes)
    }
}
