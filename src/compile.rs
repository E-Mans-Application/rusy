use proc_macro2::{self as pm2, TokenStream};
use quote::{ToTokens, TokenStreamExt, quote};

use crate::{
    ast::{BinOp, Literal, SpannedIdent, UnOp, Var, VarType},
    tast::{ExprType, Function, TypedEquation, TypedExpr, TypedExprVariant, TypedFile, TypedNode},
};

fn decl_flow() -> TokenStream {
    quote! {
        struct Fby<T>(T);
        impl<T> Fby<T> {
            fn new(init: T) -> Self {
                Self(init)
            }
            fn step(&mut self, value: T) -> T {
                std::mem::replace(&mut self.0, value)
            }
        }
    }
}

impl ToTokens for Literal {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        match self {
            Self::LitBool(val) => tokens.append(pm2::Ident::new(
                if *val { "true" } else { "false" },
                pm2::Span::call_site(),
            )),
            Self::LitFloat(val) => tokens.append(pm2::Literal::f64_suffixed(*val)),
            Self::LitInt(val) => tokens.append(pm2::Literal::i64_suffixed(*val)),
        }
    }
}

impl ToTokens for SpannedIdent<'_> {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        tokens.append(pm2::Ident::new(&self.ident(), pm2::Span::call_site()));
    }
}

impl ToTokens for Var<'_> {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let name = pm2::Ident::new(self.name(), pm2::Span::call_site());
        let typ = self.typ();
        tokens.extend(quote! { #name: #typ });
    }
}

impl ToTokens for VarType {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        match self {
            Self::Bool => tokens.append(pm2::Ident::new("bool", pm2::Span::call_site())),
            Self::Int => tokens.append(pm2::Ident::new("i64", pm2::Span::call_site())),
            Self::Float => tokens.append(pm2::Ident::new("f64", pm2::Span::call_site())),
        }
    }
}
impl ToTokens for ExprType {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        match self {
            Self::Base(var) => var.to_tokens(tokens),
            Self::Tuple(types) => {
                tokens.extend(quote! { (#(#types),*) });
            }
        }
    }
}

impl ToTokens for UnOp {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        match self {
            Self::Pre => unreachable!(),
            Self::Minus => {
                tokens.append(pm2::Punct::new('-', pm2::Spacing::Joint));
            }
            Self::Not => {
                tokens.append(pm2::Punct::new('!', pm2::Spacing::Joint));
            }
        }
    }
}

impl ToTokens for BinOp {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        match self {
            Self::Arrow => unreachable!(),
            Self::And => tokens.extend(quote! { && }),
            Self::Or => tokens.extend(quote! { || }),
            Self::Eq => tokens.extend(quote! { == }),
            Self::Neq => tokens.extend(quote! { == }),
            Self::Gt => tokens.extend(quote! { > }),
            Self::Ge => tokens.extend(quote! { >= }),
            Self::Lt => tokens.extend(quote! { < }),
            Self::Le => tokens.extend(quote! { <= }),
            Self::Plus => tokens.append(pm2::Punct::new('+', proc_macro2::Spacing::Alone)),
            Self::Minus => tokens.append(pm2::Punct::new('-', proc_macro2::Spacing::Alone)),
            Self::Mul => tokens.append(pm2::Punct::new('*', proc_macro2::Spacing::Alone)),
            Self::Div => tokens.append(pm2::Punct::new('/', proc_macro2::Spacing::Alone)),
            Self::Mod => tokens.append(pm2::Punct::new('%', proc_macro2::Spacing::Alone)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct NodeState {
    fields: Vec<(pm2::Ident, ExprType, Option<TokenStream>)>,
    stmts: TokenStream,
}

impl NodeState {
    pub fn new() -> Self {
        Self {
            fields: vec![],
            stmts: TokenStream::new(),
        }
    }
    pub fn new_field(mut self, typ: ExprType, init: Option<TokenStream>) -> (Self, TokenStream) {
        let id = pm2::Ident::new(&format!("v{}", self.fields.len()), pm2::Span::call_site());
        let id_tokens = quote! { self.#id };
        self.fields.push((id, typ, init));
        (self, id_tokens)
    }
    pub fn eventually(mut self, update: TokenStream) -> Self {
        self.stmts.extend(update);
        self
    }

    pub fn fields(&self) -> &[(pm2::Ident, ExprType, Option<TokenStream>)] {
        &self.fields
    }
    pub fn update_statements(&self) -> &TokenStream {
        &self.stmts
    }
}

impl<'i> TypedExpr<'i> {
    pub fn compile(&self, state: NodeState) -> (NodeState, TokenStream) {
        match self.variant() {
            TypedExprVariant::Lit(lit) => (state, quote! { #lit }),
            TypedExprVariant::Ident(ident) => (state, quote! { #ident }),
            TypedExprVariant::BinOp(BinOp::Arrow, lhs, rhs) => {
                let (state, guard) = state.new_field(VarType::Bool.into(), Some(quote! { true }));

                let (state, lhs_tokens) = lhs.compile(state);
                let (state, rhs_tokens) = rhs.compile(state);
                let state = state.eventually(quote! { #guard = false; });
                (
                    state,
                    quote! { if #guard { #lhs_tokens } else { #rhs_tokens} },
                )
            }
            TypedExprVariant::UnOp(UnOp::Pre, expr) => {
                let (state, var) = state.new_field(expr.typ().clone(), None);
                let (state, tokens) = expr.compile(state);
                let state = state.eventually(quote! { #var = #tokens; });
                (state, quote! { #var })
            }
            TypedExprVariant::IfThenElse(cond, if_true, if_false) => {
                let (state, cond_tokens) = cond.compile(state);
                let (state, if_true_tokens) = if_true.compile(state);
                let (state, if_false_tokens) = if_false.compile(state);
                (
                    state,
                    quote! { if #cond_tokens { #if_true_tokens } else { #if_false_tokens }},
                )
            }
            TypedExprVariant::FunApp(f, args) => match f {
                Function::CastFloatToInt => match &**args {
                    [arg] => {
                        let (state, tokens) = arg.compile(state);
                        (state, quote! { (#tokens) as i64 })
                    }
                    _ => unreachable!(),
                },
                Function::CastIntToFloat => match &**args {
                    [arg] => {
                        let (state, tokens) = arg.compile(state);
                        (state, quote! { (#tokens) as f64 })
                    }
                    _ => unreachable!(),
                },
                _ => todo!(),
            },
            TypedExprVariant::UnOp(op, expr) => {
                let (state, tokens) = expr.compile(state);
                (state, quote! { #op #tokens })
            }
            TypedExprVariant::BinOp(op, lhs, rhs) => {
                let (state, lhs_tokens) = lhs.compile(state);
                let (state, rhs_tokens) = rhs.compile(state);
                (state, quote! { (#lhs_tokens #op #rhs_tokens) })
            }
            TypedExprVariant::Tuple(tuple) => {
                let (state, tokens) =
                    tuple
                        .iter()
                        .fold((state, vec![]), |(state, mut tokens), expr| {
                            let (state, expr_tokens) = expr.compile(state);
                            tokens.push(expr_tokens);
                            (state, tokens)
                        });
                (state, quote! { (#(#tokens),*) })
            }
        }
    }
}

impl<'i> TypedEquation<'i> {
    pub fn compile(&self, state: NodeState) -> (NodeState, TokenStream) {
        let (state, expr) = self.expr().compile(state);
        let lvalues = self.lvalues();
        (state, quote! { let (#(#lvalues),*) = #expr; })
    }
}

impl<'i> TypedNode<'i> {
    pub fn compile(&self) -> TokenStream {
        let (state, body) = self.equations().iter().fold(
            (NodeState::new(), TokenStream::new()),
            |(state, mut tokens), equation| {
                let (state, eq_tokens) = equation.compile(state);
                tokens.extend(eq_tokens);
                (state, tokens)
            },
        );

        let ident = pm2::Ident::new(&format!("node_{}", self.name()), pm2::Span::call_site());
        let fields = state
            .fields()
            .iter()
            .map(|(field, typ, _)| quote! { #field: #typ })
            .collect::<Vec<_>>();

        let input_args = self.input_args();

        let output_types = self
            .output_args()
            .iter()
            .map(|arg| arg.typ())
            .collect::<ExprType>();

        let update_exprs = state.update_statements();
        let ret_exprs = self
            .output_args()
            .iter()
            .map(|arg| {
                let name = arg.spanned_name();
                quote! { #name }
            })
            .collect::<Vec<_>>();

        let init_exprs = state
            .fields()
            .iter()
            .filter_map(|(id, _, init)| init.as_ref().map(|init| quote! { #id: #init }))
            .collect::<Vec<_>>();
        let init_expr = quote! { #(#init_exprs),* };
        let init_expr = if init_exprs.len() != state.fields().len() {
            quote! { #init_expr, ..Default::default() }
        } else {
            init_expr
        };

        let reset_exprs = state
            .fields()
            .iter()
            .filter_map(|(id, _, init)| init.as_ref().map(|init| quote! { self.#id = #init; }))
            .collect::<Vec<_>>();

        quote! {
            #[allow(non_camel_case_types)]
            #[derive(Default)]
            pub struct #ident { #(#fields),* }
            impl #ident {
                pub fn new() -> Self {
                    Self { #init_expr }
                }
                pub fn reset(&mut self) {
                    #(#reset_exprs)*
                }
                #[allow(unused_parens)]
                pub fn step(&mut self, #(#input_args),*) -> #output_types {
                    #body
                    #update_exprs
                    return (#(#ret_exprs),*)
                }
            }
        }
    }
}

impl<'i> TypedFile<'i> {
    pub fn compile(&self) -> TokenStream {
        self.nodes()
            .iter()
            .fold(TokenStream::new(), |mut tokens, node| {
                tokens.extend(node.compile());
                tokens
            })
    }
}
