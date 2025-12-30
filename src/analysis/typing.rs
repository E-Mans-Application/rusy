use auto_enums::auto_enum;

use crate::{
    analysis::FileEnv,
    ast::{
        Arg, BinOp, Expr, ExprKind, ExprType, Literal, Name, NodeSignature, Span, Spannable,
        SpannedName, TypedEquation, TypedExpr, TypedExprKind, TypedFile, TypedNode, TypedNodeItem,
        UnOp, UntypedEquation, UntypedExpr, UntypedFile, UntypedNode, UntypedNodeItem, Var,
        VarType, merge_spans,
    },
    error::{Error, Result},
    utils::EnvHashMap,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum VarMutability {
    Input,
    Writeable,
}

#[derive(Clone, Debug)]
struct TypingEnv<'env, 'i> {
    nodes: &'env FileEnv<'i>,
    vars: EnvHashMap<Name, (Var<'i>, VarMutability)>,
}

impl<'env, 'i> TypingEnv<'env, 'i> {
    pub fn new(file: &'env FileEnv<'i>, node: &UntypedNode<'i>) -> Result<Self> {
        let this = Self {
            nodes: file,
            vars: EnvHashMap::new(),
        };

        let this = node.input_args().iter().try_fold(this, |this, var| {
            this.add_var(var.clone(), VarMutability::Input)
        })?;

        let this = node
            .output_args()
            .iter()
            .chain(node.local_vars())
            .try_fold(this, |this, var| {
                this.add_var(var.clone(), VarMutability::Writeable)
            })?;

        Ok(this)
    }

    fn add_var(mut self, var: Var<'i>, mutability: VarMutability) -> Result<Self> {
        let span = var.span();
        self.vars
            .insert(*var.name(), (var, mutability), |(previous, _)| {
                Error::new(
                    format!("redeclaration of variable `{}`", previous.name()),
                    span,
                )
                .hint(
                    format!("variable `{}` previously defined here", previous.name()),
                    previous.span(),
                )
            })?;
        Ok(self)
    }

    pub fn find_var(&self, name: SpannedName<'_>) -> Result<&(Var<'i>, VarMutability)> {
        self.vars
            .get(&name)
            .ok_or_else(|| Error::unbound_variable(name))
    }

    pub fn find_node(&self, name: SpannedName<'_>) -> Result<&NodeSignature<'i>> {
        self.nodes.find_node(name)
    }

    pub fn as_var_map(&self) -> &EnvHashMap<Name, (Var<'i>, VarMutability)> {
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

impl<'i> TypedExprKind<'i> {
    fn check_type(&self, env: &TypingEnv<'_, 'i>) -> Result<ExprType> {
        match self {
            ExprKind::Lit(lit) => Ok(lit.as_type().into()),
            ExprKind::Ident(ident) => {
                let (var, _) = env.find_var(*ident)?;
                Ok(var.typ().into())
            }
            ExprKind::NodeApp(name, args) => {
                let node = env.find_node(*name)?;

                let arg_type = args.iter().flat_map(TypedExpr::typ).collect::<ExprType>();
                let expected_typ = node.input_args().iter().map(Arg::typ).collect();
                arg_type
                    .check_type(&expected_typ, name.span())
                    .map_err(|_| {
                        tuple_type_hint(name.span(), &expected_typ, args)
                            .hint("arguments to this node are incorrect", name.span())
                    })?;

                Ok(node.output_args().iter().map(Arg::typ).collect())
            }
            ExprKind::IfThenElse(cond, if_true, if_false) => {
                cond.check_type(&ExprType::Base(VarType::Bool))?;
                if if_true.typ() != if_false.typ() {
                    return Err(Error::new(
                        format!(
                            "`if` and `else` branches have incompatible types (`{}` vs `{}`)",
                            if_true.typ(),
                            if_false.typ()
                        ),
                        if_false.span(),
                    ));
                }

                Ok(if_true.typ().clone())
            }
            ExprKind::Merge(clock, if_true, if_false) => {
                let (var, _) = env.find_var(*clock)?;
                ExprType::from(var.typ()).check_type(&VarType::Bool.into(), clock.span())?;

                if_false.check_type(if_true.typ())?;

                Ok(if_true.typ().clone())
            }
            ExprKind::When(_, clock, expr) => {
                let (var, _) = env.find_var(*clock)?;
                ExprType::from(var.typ()).check_type(&VarType::Bool.into(), clock.span())?;

                Ok(expr.typ().clone())
            }
            ExprKind::UnOp(op, expr) => op
                .output_type(expr.typ(), expr.span())
                .map_err(|err| err.hint("operand to this operator is incorrect", op.span())),
            ExprKind::BinOp(op, lhs, rhs) => op
                .output_type(
                    lhs,
                    rhs,
                    merge_spans(lhs.span(), rhs.span()).unwrap_or(lhs.span()),
                )
                .map_err(|err| err.hint("operands to this operator are incorrect", op.span())),
            ExprKind::Tuple(exprs) => Ok(exprs.iter().flat_map(TypedExpr::typ).collect()),
        }
    }
}

impl<'i> UntypedExpr<'i> {
    fn typed(&self, env: &TypingEnv<'_, 'i>) -> Result<TypedExpr<'i>> {
        let variant = self.kind().map(|expr| expr.typed(env))?;
        let typ = variant.check_type(env)?;
        Ok(TypedExpr::new(variant, typ, self.span()))
    }
}

impl<'i> TypedExpr<'i> {
    fn check_type(&self, expected: &ExprType) -> Result<()> {
        self.typ()
            .check_type(expected, self.span())
            .map_err(|err| match self.kind() {
                ExprKind::Tuple(exprs) => err.group(tuple_type_hint(self.span(), expected, exprs)),
                _ => err,
            })
    }
}

impl UnOp {
    fn output_type(self, input_type: &ExprType, span: Span<'_>) -> Result<ExprType> {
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
            Self::PrimCast(VarType::Float) => {
                input_type.check_type(&VarType::Int.into(), span)?;
                Ok(VarType::Float.into())
            }
            Self::PrimCast(VarType::Int) => {
                input_type.check_type(&VarType::Float.into(), span)?;
                Ok(VarType::Int.into())
            }
            Self::PrimCast(typ) => Err(Error::new(
                format!("unsupported primitive cast to type {typ}"),
                span,
            )),
        }
    }
}

impl BinOp {
    fn output_type(
        self,
        lhs: &TypedExpr<'_>,
        rhs: &TypedExpr<'_>,
        span: Span<'_>,
    ) -> Result<ExprType> {
        match self {
            Self::And | Self::Or | Self::Impl => {
                lhs.check_type(&VarType::Bool.into())?;
                rhs.check_type(&VarType::Bool.into())?;
                Ok(VarType::Bool.into())
            }
            Self::Plus | Self::Minus | Self::Mul | Self::Div => {
                if lhs.typ().is_numeric() && rhs.typ().is_numeric() {
                    rhs.check_type(lhs.typ())?;
                    Ok(lhs.typ().clone())
                } else {
                    Err(Error::new(
                        format!(
                            "arithmetic operation cannot be applied to operands of type `{}` and `{}`",
                            lhs.typ(),
                            rhs.typ()
                        ),
                        span,
                    ))
                }
            }
            Self::Mod => {
                lhs.check_type(&VarType::Int.into())?;
                rhs.check_type(&VarType::Int.into())?;
                Ok(VarType::Int.into())
            }
            Self::Eq | Self::Neq => {
                rhs.check_type(lhs.typ())?;
                Ok(VarType::Bool.into())
            }
            Self::Gt | Self::Ge | Self::Lt | Self::Le => {
                if lhs.typ().is_numeric() && rhs.typ().is_numeric() {
                    rhs.check_type(lhs.typ())?;
                    Ok(VarType::Bool.into())
                } else {
                    Err(Error::new(
                        format!(
                            "cannot compare operands of types `{}` and `{}`",
                            lhs.typ(),
                            rhs.typ()
                        ),
                        span,
                    ))
                }
            }
            Self::Arrow | Self::Fby => {
                rhs.check_type(lhs.typ())?;
                Ok(lhs.typ().clone())
            }
        }
    }
}

impl<'i> UntypedEquation<'i> {
    fn typed(&self, env: &TypingEnv<'_, 'i>) -> Result<TypedEquation<'i>> {
        let typed_expr = self.expr().typed(env)?;

        let lvalues_types = self
            .lvalues()
            .iter()
            .map(|lvalue| {
                let (var, mutability) = env.find_var(*lvalue)?;

                if *mutability == VarMutability::Writeable {
                    Ok(var.typ())
                } else {
                    Err(Error::new(
                        format!("cannot assign to immutable variable `{lvalue}`"),
                        lvalue.span(),
                    )
                    .hint("variable declared in input position here", var.span()))
                }
            })
            .collect::<Result<ExprType>>()?;

        typed_expr.check_type(&lvalues_types).map_err(|err| {
            err.hint(
                "type mismatch for value assigned to this pattern",
                self.span(),
            )
        })?;

        Ok(TypedEquation::new(
            self.lvalues().to_vec(),
            typed_expr,
            self.span(),
        ))
    }
}

impl<'i> UntypedNodeItem<'i> {
    fn typed(&self, env: &TypingEnv<'_, 'i>) -> Result<TypedNodeItem<'i>> {
        match self {
            Self::Equation(equation) => equation.typed(env).map(TypedNodeItem::Equation),
            Self::ResetBlock { body, condition } => {
                let typed_condition = condition.typed(env)?;
                typed_condition.check_type(&VarType::Bool.into())?;

                let typed_body = body
                    .iter()
                    .map(|item| item.typed(env))
                    .collect::<Result<_>>()?;
                Ok(TypedNodeItem::ResetBlock {
                    body: typed_body,
                    condition: typed_condition,
                })
            }
        }
    }
}

impl<'i> TypedNodeItem<'i> {
    #[auto_enum(Iterator)]
    fn equations_raw(&self) -> impl Iterator<Item = &TypedEquation<'i>> {
        match self {
            Self::Equation(equation) => std::iter::once(equation),
            Self::ResetBlock { body, .. } => body
                .iter()
                .flat_map(Self::equations_raw)
                .collect::<Vec<_>>()
                .into_iter(),
        }
    }
}

impl<'i> UntypedNode<'i> {
    fn typed(&self, env: &FileEnv<'i>) -> Result<TypedNode<'i>> {
        let env: TypingEnv<'_, 'i> = TypingEnv::new(env, &self)?;
        let typed_body = self
            .body()
            .iter()
            .map(|item| item.typed(&env))
            .collect::<Result<Vec<_>>>()?;

        let assigned = typed_body
            .iter()
            .flat_map(TypedNodeItem::equations_raw)
            .try_fold(EnvHashMap::new(), |acc, equation| {
                equation.lvalues().iter().try_fold(acc, |acc, lvalue| {
                    acc.with(**lvalue, lvalue.span(), |previous| {
                        Error::new(
                            format!("cannot assign to variable `{lvalue}` more than once"),
                            lvalue.span(),
                        )
                        .hint(
                            format!("variable `{lvalue}` previously assigned here"),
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
            Ok(TypedNode::new(
                self.name(),
                self.input_args().to_vec(),
                self.output_args().to_vec(),
                self.local_vars().to_vec(),
                typed_body,
            ))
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
    }
}

impl<'i> UntypedFile<'i> {
    pub(super) fn typed(&self, env: FileEnv<'i>) -> Result<(FileEnv<'i>, TypedFile<'i>)> {
        let (env, typed_nodes) =
            self.nodes()
                .iter()
                .try_fold((env, vec![]), |(env, mut typed_nodes), node| {
                    let typed_node = node.typed(&env)?;
                    let env = env.add_node(typed_node.make_signature())?;
                    typed_nodes.push(typed_node);
                    Ok::<_, Error>((env, typed_nodes))
                })?;
        Ok((env, TypedFile::new(typed_nodes)))
    }
}

fn tuple_type_hint(span: Span<'_>, expected: &ExprType, actual: &[TypedExpr<'_>]) -> Error {
    let mut iter = expected.iter();
    for expr in actual {
        let typ = expr.typ();
        let expected_expr_typ = iter.by_ref().take(typ.tuple_len()).collect::<ExprType>();

        if typ != &expected_expr_typ {
            if expected_expr_typ.tuple_len() == 0 {
                return Error::new("unexpected expression", expr.span());
            }
            match expr.kind() {
                ExprKind::Tuple(exprs) => {
                    return tuple_type_hint(span, &expected_expr_typ, exprs);
                }
                _ => return expr.check_type(&expected_expr_typ).unwrap_err(),
            }
        }
    }
    Error::new("too few values", span)
}
