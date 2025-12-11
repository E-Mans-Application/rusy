use pest::Span;

use crate::{
    ast::{
        BinOp, Equation, Expr, ExprVariant, File, Ident, Literal, Node, NodeSignature,
        SpannedIdent, UnOp, Var, VarType,
    },
    error::{Error, Result},
    parser::Parse,
    tast::{ExprType, Function, TypedEquation, TypedExpr, TypedExprVariant, TypedFile, TypedNode},
    utils::EnvHashMap,
};

#[derive(Debug, Clone)]
pub struct FileEnv<'i> {
    nodes: EnvHashMap<Ident, NodeSignature<'i>>,
}

impl<'i> FileEnv<'i> {
    const INT_OF_REAL: &'static str = "int_of_real";
    const REAL_OF_INT: &'static str = "real_of_int";

    pub fn new() -> Result<Self> {
        Ok(Self {
            nodes: EnvHashMap::new(),
        })
    }

    pub fn add_node(mut self, node: &TypedNode<'i>) -> Result<Self> {
        let sig = node.signature();
        self.nodes
            .insert(node.name().clone(), sig.clone(), |previous| {
                Error::new(
                    format!("redeclaration of node `{}`", node.name()),
                    sig.span(),
                )
                .hint(
                    format!("node `{}` previously defined here", node.name()),
                    previous.span(),
                )
            })?;
        Ok(self)
    }

    pub fn find_node(&self, name: &SpannedIdent<'i>) -> Result<&NodeSignature<'i>> {
        let ident = name.ident();
        self.nodes
            .get(ident)
            .ok_or_else(|| Error::new(format!("unbound node `{ident}`"), name.span()))
    }
    pub fn find_app(
        &self,
        name: SpannedIdent<'i>,
    ) -> Result<(Function<'i>, Vec<VarType>, Vec<VarType>)> {
        match &**name.ident() {
            Self::INT_OF_REAL => Ok((
                Function::CastFloatToInt,
                vec![VarType::Float],
                vec![VarType::Int],
            )),
            Self::REAL_OF_INT => Ok((
                Function::CastIntToFloat,
                vec![VarType::Int],
                vec![VarType::Float],
            )),
            _ => {
                let node = self.find_node(&name)?;
                Ok((
                    Function::Node {
                        call: name,
                        decl: node.span(),
                    },
                    node.input_types(),
                    node.output_types(),
                ))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VarMutability {
    Input,
    Writeable,
}

#[derive(Clone, Debug)]
pub struct NodeEnv<'env, 'i> {
    nodes: &'env FileEnv<'i>,
    vars: EnvHashMap<Ident, (Var<'i>, VarMutability)>,
}

impl<'env, 'i> NodeEnv<'env, 'i> {
    pub fn new(file: &'env FileEnv<'i>, node: &Node<'i>) -> Result<Self> {
        let mut this = Self {
            nodes: file,
            vars: EnvHashMap::new(),
        };

        for var in node.input_args() {
            this.add_var(var.clone(), VarMutability::Input)?;
        }
        for var in node.output_args() {
            this.add_var(var.clone(), VarMutability::Writeable)?;
        }
        for var in node.local_vars() {
            this.add_var(var.clone(), VarMutability::Writeable)?;
        }

        Ok(this)
    }

    fn add_var(&mut self, var: Var<'i>, mutability: VarMutability) -> Result<()> {
        let span = var.span();
        self.vars
            .insert(var.name().clone(), (var, mutability), |(previous, _)| {
                Error::new(
                    format!("redeclaration of variable `{}`", previous.name()),
                    span,
                )
                .hint(
                    format!("variable `{}` previously defined here", previous.name()),
                    previous.span(),
                )
            })
    }

    pub fn find_var(&self, name: &SpannedIdent<'i>) -> Result<&(Var<'i>, VarMutability)> {
        let ident = name.ident();
        self.vars
            .get(ident)
            .ok_or_else(|| Error::new(format!("unbound variable `{ident}`"), name.span()))
    }

    pub fn find_app(
        &self,
        name: SpannedIdent<'i>,
    ) -> Result<(Function<'i>, Vec<VarType>, Vec<VarType>)> {
        self.nodes.find_app(name)
    }

    pub fn as_var_map(&self) -> &EnvHashMap<Ident, (Var<'i>, VarMutability)> {
        &self.vars
    }
}

impl Literal {
    pub fn as_type(&self) -> VarType {
        match self {
            Self::LitBool(_) => VarType::Bool,
            Self::LitFloat(_) => VarType::Float,
            Self::LitInt(_) => VarType::Int,
        }
    }
}

impl<'i> Expr<'i> {
    pub fn typed(&self, env: &NodeEnv<'_, 'i>) -> Result<TypedExpr<'i>> {
        let variant = self.variant();
        let span = self.span();
        match variant {
            ExprVariant::Lit(lit) => Ok(TypedExpr::new(
                TypedExprVariant::Lit(*lit),
                lit.as_type().into(),
                span,
            )),
            ExprVariant::Ident(ident) => {
                let (var, _) = env.find_var(&ident)?;
                Ok(TypedExpr::new(
                    TypedExprVariant::Ident(var.spanned_name().clone()),
                    var.typ().into(),
                    span,
                ))
            }
            ExprVariant::FunApp(name, args) => {
                let (name, input_types, output_types) = env.find_app(name.clone())?;

                let typed_args = args
                    .into_iter()
                    .map(|expr| expr.typed(env))
                    .collect::<Result<Vec<_>>>()?;

                type_check_args(span, &input_types, &typed_args)
                    .map_err(|err| err.hint("arguments to this function are incorrect", span))
                    .map_err(|err| match &name {
                        Function::Node { decl, .. } => err.hint(
                            format!(
                                "node defined here with arguments {}",
                                ExprType::from(&input_types[..])
                            ),
                            *decl,
                        ),
                        _ => err,
                    })?;

                Ok(TypedExpr::new(
                    TypedExprVariant::FunApp(name, typed_args),
                    output_types.into(),
                    span,
                ))
            }
            ExprVariant::IfThenElse(cond, if_true, if_false) => {
                let typed_cond = cond.typed(env)?;
                let typed_if_true = if_true.typed(env)?;
                let typed_if_false = if_false.typed(env)?;

                typed_cond.check_type(&ExprType::Base(VarType::Bool))?;
                if typed_if_true.typ() != typed_if_false.typ() {
                    return Err(Error::new(
                        format!(
                            "`if` and `else` branches have incompatible types (`{}` vs `{}`)",
                            typed_if_true.typ(),
                            typed_if_false.typ()
                        ),
                        typed_if_false.span(),
                    ));
                }

                let typ = typed_if_true.typ().clone();
                Ok(TypedExpr::new(
                    TypedExprVariant::if_then_else(typed_cond, typed_if_true, typed_if_false),
                    typ,
                    span,
                ))
            }
            ExprVariant::UnOp(op, expr) => {
                let typed_expr = expr.typed(env)?;
                op.apply(typed_expr, span)
                    .map_err(|err| err.hint("operand to this operator is incorrect", span))
            }
            ExprVariant::BinOp(op, lhs, rhs) => {
                let typed_lhs = lhs.typed(env)?;
                let typed_rhs = rhs.typed(env)?;

                op.apply(typed_lhs, typed_rhs, span)
                    .map_err(|err| err.hint("operands to this operator are incorrect", span))
            }
            ExprVariant::Tuple(exprs) => {
                let typed_exprs = exprs
                    .into_iter()
                    .map(|expr| expr.typed(env))
                    .collect::<Result<Vec<_>>>()?;
                let typ = typed_exprs.iter().map(|expr| expr.typ().clone()).collect();

                Ok(TypedExpr::new(
                    TypedExprVariant::Tuple(typed_exprs),
                    typ,
                    span,
                ))
            }
        }
    }
}

impl UnOp {
    pub fn output_type(self, input_type: &ExprType, span: Span<'_>) -> Result<ExprType> {
        match self {
            Self::Pre => Ok(input_type.clone()),
            Self::Minus => {
                if input_type.is_numeric() {
                    Ok(input_type.clone())
                } else {
                    Err(Error::new(
                        format!("operator `-` cannot be applied to operand of type {input_type}"),
                        span,
                    ))
                }
            }
            Self::Not => {
                if *input_type == ExprType::Base(VarType::Bool) {
                    Ok(ExprType::Base(VarType::Bool))
                } else {
                    Err(Error::new(
                        format!("operand of type {input_type} cannot be negated"),
                        span,
                    ))
                }
            }
        }
    }

    pub fn apply<'i>(self, expr: TypedExpr<'i>, span: Span<'i>) -> Result<TypedExpr<'i>> {
        let typ = self.output_type(expr.typ(), span)?;

        Ok(TypedExpr::new(
            TypedExprVariant::un_op(self, expr),
            typ,
            span,
        ))
    }
}

impl BinOp {
    pub fn apply<'i>(
        self,
        lhs: TypedExpr<'i>,
        rhs: TypedExpr<'i>,
        span: Span<'i>,
    ) -> Result<TypedExpr<'i>> {
        let output_type = match self {
            Self::And | Self::Or | Self::Impl => {
                lhs.check_type(&VarType::Bool.into())?;
                rhs.check_type(&VarType::Bool.into())?;
                VarType::Bool.into()
            }
            Self::Plus | Self::Minus | Self::Mul | Self::Div => {
                if lhs.typ().is_numeric() && rhs.typ().is_numeric() {
                    rhs.check_type(lhs.typ())?;
                    lhs.typ().clone()
                } else {
                    return Err(Error::new(
                        format!(
                            "arithmetic operation cannot be applied to operands of type `{}` and `{}`",
                            lhs.typ(),
                            rhs.typ()
                        ),
                        span,
                    ));
                }
            }
            Self::Mod => {
                lhs.check_type(&VarType::Int.into())?;
                rhs.check_type(&VarType::Int.into())?;
                VarType::Int.into()
            }
            Self::Eq | Self::Neq => {
                rhs.check_type(lhs.typ())?;
                VarType::Bool.into()
            }
            Self::Gt | Self::Ge | Self::Lt | Self::Le => {
                if lhs.typ().is_numeric() && rhs.typ().is_numeric() {
                    rhs.check_type(lhs.typ())?;
                    VarType::Bool.into()
                } else {
                    return Err(Error::new(
                        format!(
                            "cannot compare operands of types `{}` and `{}`",
                            lhs.typ(),
                            rhs.typ()
                        ),
                        span,
                    ));
                }
            }
            Self::Arrow => {
                rhs.check_type(lhs.typ())?;
                lhs.typ().clone()
            }
        };

        Ok(TypedExpr::new(
            TypedExprVariant::bin_op(self, lhs, rhs),
            output_type,
            span,
        ))
    }
}

impl<'i> Equation<'i> {
    pub fn typed(self, env: &NodeEnv<'_, 'i>) -> Result<TypedEquation<'i>> {
        self.map(|lvalues, expr, span| {
            let typed_expr = expr.typed(env)?;

            let lvalues_types = lvalues
                .iter()
                .map(|lvalue| {
                    let (var, mutability) = env.find_var(&lvalue)?;

                    if *mutability == VarMutability::Writeable {
                        Ok(var.typ())
                    } else {
                        Err(Error::new(
                            format!("cannot assign to immutable variable `{}`", lvalue.ident()),
                            lvalue.span(),
                        )
                        .hint("variable declared in input position here", var.span()))
                    }
                })
                .collect::<Result<ExprType>>()?;

            // TODO better error message
            typed_expr.check_type(&lvalues_types).map_err(|err| {
                err.hint("type mismatch for value assigned to this pattern", span)
            })?;

            Ok(TypedEquation::new(lvalues, typed_expr, span))
        })
    }
}

impl<'i> Node<'i> {
    pub fn typed(self, env: &FileEnv<'i>) -> Result<TypedNode<'i>> {
        let env = NodeEnv::new(env, &self)?;
        self.map(|signature, local_vars, equations| {
            let typed_equations = equations
                .into_iter()
                .map(|eq| eq.typed(&env))
                .collect::<Result<Vec<_>>>()?;

            let assigned =
                typed_equations
                    .iter()
                    .try_fold(EnvHashMap::new(), |acc, equation| {
                        equation.lvalues().iter().try_fold(acc, |acc, lvalue| {
                            acc.with(lvalue.ident().clone(), lvalue.span(), |previous| {
                                Error::new(
                                    format!(
                                        "cannot assign to variable `{}` more than once",
                                        lvalue.ident()
                                    ),
                                    lvalue.span(),
                                )
                                .hint(
                                    format!(
                                        "variable `{}` previously assigned here",
                                        lvalue.ident()
                                    ),
                                    *previous,
                                )
                            })
                        })
                    })?;

            // This should be checked when type-checking equations
            assert_eq!(assigned.difference(env.as_var_map()).count(), 0);

            let unassigned = env
                .as_var_map()
                .difference(&assigned)
                .filter(|(_, (_, mutability))| *mutability == VarMutability::Writeable)
                .collect::<Vec<_>>();

            if unassigned.is_empty() {
                Ok(TypedNode::new(signature, local_vars, typed_equations))
            } else {
                let err = Error::new(
                    format!("variable `{}` is not assigned", unassigned[0].0),
                    unassigned[0].1.0.span(),
                );
                let err = unassigned[1..].iter().fold(err, |err, (ident, (var, _))| {
                    err.hint(
                        format!("additionally, variable `{}` is not assigned", ident),
                        var.span(),
                    )
                });
                Err(err)
            }
        })
    }
}

impl<'i> File<'i> {
    pub fn typed(self) -> Result<TypedFile<'i>> {
        let env = FileEnv::new()?;
        self.map(|nodes| {
            let (_, typed_nodes) =
                nodes
                    .into_iter()
                    .try_fold((env, vec![]), |(env, mut typed_nodes), node| {
                        let typed_node = node.typed(&env)?;
                        let env = env.add_node(&typed_node)?;
                        typed_nodes.push(typed_node);
                        Ok::<_, Error>((env, typed_nodes))
                    })?;
            Ok(TypedFile::new(typed_nodes))
        })
    }
}

fn type_check_args(span: Span<'_>, expected: &[VarType], actual: &[TypedExpr<'_>]) -> Result<()> {
    fn wrong_nested_tuple(message: impl Into<String>, typ: &ExprType, span: Span<'_>) -> Error {
        Error::new(message, span).hint(format!("this expression has type `{typ}`"), span)
    }

    if expected.len() == actual.len() {
        for (expected_arg, arg) in std::iter::zip(expected, actual) {
            arg.check_type(&expected_arg.into())?;
        }
        Ok(())
    } else {
        let mut expected_iter = expected.iter();
        for arg in actual {
            match arg.typ() {
                ExprType::Base(_) => {
                    if let Some(expected_typ) = expected_iter.next() {
                        arg.check_type(&expected_typ.into())?;
                    } else {
                        return Err(Error::new("unexpected argument", arg.span()));
                    }
                }
                tuple_typ @ ExprType::Tuple(types) => {
                    assert!(!types.is_empty());
                    for (i, typ) in types.iter().enumerate() {
                        if let Some(expected_arg) = expected_iter.next() {
                            if *typ != expected_arg.into() {
                                let err = wrong_nested_tuple(
                                    format!(
                                        "expected type `{expected_arg}` at position `{i}`; got `{typ}` instead"
                                    ),
                                    tuple_typ,
                                    arg.span(),
                                );
                                let err = if typ.is_tuple() {
                                    err.hint(
                                        "nested tuples are not supported here and are not unpacked",
                                        arg.span(),
                                    )
                                } else {
                                    err
                                };
                                return Err(err);
                            }
                        } else if i == 0 {
                            return Err(Error::new("unexpected argument", arg.span()));
                        } else {
                            return Err(wrong_nested_tuple(
                                "nested tuple has too many values",
                                tuple_typ,
                                arg.span(),
                            ));
                        }
                    }
                }
            }
        }
        if expected_iter.next().is_some() {
            Err(Error::new("too few arguments", span))
        } else {
            Ok(())
        }
    }
}

#[test]
fn test_type() {
    if let Err(err) = File::parse_str(
        "
    --comment
    /* mult /* line comment
    continud comment */
    node swap(x: int; y: int; z: int) returns (y_out, x_out: int);
    let 
    (x_out, y_out) = (x,5);
    tel
    node check (x: int; y: int) returns (OK: bool; t: real);
            let
            (OK, t) = check(swap((x,(y, 0))));
            tel",
    )
    .unwrap()
    .typed()
    {
        println!("{err}");
    }
}
