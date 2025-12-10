use crate::{
    ast::{Expr, ExprVariant, Ident, Literal, NodeSignature, Var, VarType},
    error::{Error, Result},
    tast::{ExprType, Function, TypedExpr, TypedExprVariant},
};

pub struct Env<'a> {
    nodes: im::HashMap<Ident, NodeSignature<'a>>,
    vars: im::HashMap<Ident, Var<'a>>,
}

impl<'a> Env<'a> {
    const INT_OF_REAL: &'static str = "int_of_real";
    const REAL_OF_INT: &'static str = "real_of_int";

    pub fn new() -> Self {
        Self {
            nodes: im::HashMap::new(),
            vars: im::HashMap::new(),
        }
    }

    #[must_use]
    pub fn add_var(&self, var: Var<'a>) -> Self {
        Self {
            nodes: self.nodes.clone(),
            vars: self.vars.update(var.name().ident().clone(), var),
        }
    }

    #[must_use]
    pub fn add_node(&self, node: NodeSignature<'a>) -> Self {
        Self {
            nodes: self.nodes.update(node.name().ident().clone(), node),
            vars: self.vars.clone(),
        }
    }

    pub fn find_var(&self, var: &Ident) -> Option<&Var<'a>> {
        self.vars.get(var)
    }

    pub fn find_node(&self, node: &Ident) -> Option<&NodeSignature<'a>> {
        self.nodes.get(node)
    }

    pub fn find_app(&self, name: &Ident) -> Option<(Function<'a>, Vec<VarType>, ExprType)> {
        match &**name {
            Self::INT_OF_REAL => Some((
                Function::CastFloatToInt,
                vec![VarType::Float],
                ExprType::Base(VarType::Int),
            )),
            Self::REAL_OF_INT => Some((
                Function::CastIntToFloat,
                vec![VarType::Int],
                ExprType::Base(VarType::Float),
            )),
            _ => {
                let node = self.find_node(name)?;
                Some((
                    Function::Node(node.name().clone()),
                    node.input_types(),
                    node.output_type(),
                ))
            }
        }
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

impl<'a> Expr<'a> {
    pub fn typed(self, env: &Env<'a>) -> Result<TypedExpr<'a>> {
        let (variant, span) = self.into_raw_parts();
        match variant {
            ExprVariant::Lit(lit) => Ok(TypedExpr::new(
                TypedExprVariant::Lit(lit),
                lit.as_type().into(),
                span,
            )),
            ExprVariant::Ident(ident) => match env.find_var(&ident) {
                Some(var) => Ok(TypedExpr::new(
                    TypedExprVariant::Ident(var.name().clone()),
                    var.typ().into(),
                    span,
                )),
                None => Err(Error::new(format!("unbound variable {ident}"), span)),
            },
            ExprVariant::FunApp(name, args) => {
                let (name, input_types, output_type) = env
                    .find_app(&name)
                    .ok_or_else(|| Error::new(format!("node {name} not declared"), span))?;

                let typed_args = args
                    .into_iter()
                    .map(|expr| expr.typed(env))
                    .collect::<Result<Vec<_>>>()?;

                // TODO: check input args
                let input_type_flat = input_types.iter().copied().collect::<ExprType>();
                let arg_type_flat = typed_args
                    .iter()
                    .map(|expr| expr.typ().clone())
                    .collect::<ExprType>();

                if input_type_flat != arg_type_flat {
                    // TODO better error message
                    return Err(Error::wrong_type(&input_type_flat, &arg_type_flat, span));
                }

                Ok(TypedExpr::new(
                    TypedExprVariant::FunApp(name, typed_args),
                    output_type,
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
                            "`if` and `else` branches have incompatible types ({} vs {})",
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
                op.apply(typed_expr, span).map_err(|err| {
                    err.hint(Error::new("operand to this operator is incorrect", span))
                })
            }
            ExprVariant::BinOp(op, lhs, rhs) => {
                let typed_lhs = lhs.typed(env)?;
                let typed_rhs = rhs.typed(env)?;

                op.apply(typed_lhs, typed_rhs, span).map_err(|err| {
                    err.hint(Error::new("operands to this operator are incorrect", span))
                })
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
