use proc_macro2 as pm2;
use quote::{ToTokens, TokenStreamExt, format_ident, quote};

mod simulation;

pub use simulation::generate_simulation;

use crate::ast::{
    BinOp, ExprType, Literal, Name, UnOp, VarType,
    imperative::{
        Block, IdentKind, ImpAtom, ImpAtomOrTuple, ImpExpr, ImpFile, ImpNode, NodeBody,
        NodeFieldType, Statement, Target,
    },
};

impl Name {
    fn to_rust_ident(self) -> pm2::Ident {
        format_ident!("{self}")
    }
}

impl ToTokens for Name {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        tokens.append(self.to_rust_ident());
    }
}

impl ToTokens for Target<Name> {
    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        let ident = self.name().to_rust_ident();
        if self.kind() == IdentKind::Variable {
            ident.to_tokens(tokens);
        } else {
            quote! { self.#ident }.to_tokens(tokens);
        }
    }
}

impl VarType {
    fn to_rust_ident(self) -> pm2::Ident {
        match self {
            Self::Bool => format_ident!("bool"),
            Self::Int => format_ident!("i64"),
            Self::Float => format_ident!("f64"),
        }
    }
}

impl ToTokens for VarType {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        tokens.append(self.to_rust_ident());
    }
}

impl ToTokens for ExprType {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        match self {
            Self::Base(var) => var.to_tokens(tokens),
            Self::Tuple(types) => {
                tokens.extend(quote! { (#(#types),*) });
            }
        }
    }
}

impl ToTokens for Literal {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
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

impl ToTokens for UnOp {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        match self {
            Self::Pre => unreachable!(),
            Self::Minus => {
                tokens.append(pm2::Punct::new('-', pm2::Spacing::Joint));
            }
            Self::Not => {
                tokens.append(pm2::Punct::new('!', pm2::Spacing::Joint));
            }
            Self::PrimCast(_) => unreachable!(),
        }
    }
}

impl ToTokens for BinOp {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        match self {
            Self::Arrow => unreachable!(),
            Self::Fby => unreachable!(),
            Self::Impl => unreachable!(),
            Self::And => tokens.extend(quote! { && }),
            Self::Or => tokens.extend(quote! { || }),
            Self::Eq => tokens.extend(quote! { == }),
            Self::Neq => tokens.extend(quote! { == }),
            Self::Gt => tokens.extend(quote! { > }),
            Self::Ge => tokens.extend(quote! { >= }),
            Self::Lt => tokens.extend(quote! { < }),
            Self::Le => tokens.extend(quote! { <= }),
            Self::Plus => tokens.append(pm2::Punct::new('+', pm2::Spacing::Alone)),
            Self::Minus => tokens.append(pm2::Punct::new('-', pm2::Spacing::Alone)),
            Self::Mul => tokens.append(pm2::Punct::new('*', pm2::Spacing::Alone)),
            Self::Div => tokens.append(pm2::Punct::new('/', pm2::Spacing::Alone)),
            Self::Mod => tokens.append(pm2::Punct::new('%', pm2::Spacing::Alone)),
        }
    }
}

impl ToTokens for ImpAtom<Name> {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        match self {
            Self::Literal(lit) => lit.to_tokens(tokens),
            Self::Ident(ident) => ident.to_tokens(tokens),
        }
    }
}

impl ToTokens for ImpAtomOrTuple<Name> {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        match self {
            Self::Atom(atom) => atom.to_tokens(tokens),
            Self::Tuple(atoms) => tokens.extend(quote! { (#(#atoms),*) }),
        }
    }
}

impl ToTokens for ImpExpr<Name> {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        match self {
            Self::Atom(atom) => atom.to_tokens(tokens),
            Self::NodeUpdate(state, args) => {
                let state = Target::node(*state);
                tokens.extend(quote! { #state.step(#args) });
            }
            Self::UnOp(UnOp::PrimCast(typ), expr) => {
                tokens.extend(quote! { #expr as #typ });
            }
            Self::UnOp(op, expr) => {
                op.to_tokens(tokens);
                expr.to_tokens(tokens);
            }
            Self::BinOp(BinOp::Impl, lhs, rhs) => {
                tokens.extend(quote! { !#lhs || #rhs });
            }
            Self::BinOp(op, lhs, rhs) => {
                tokens.extend(quote! { #lhs #op #rhs });
            }
            Self::IfThenElse(cond, if_true, if_false) => {
                tokens.extend(quote! { if #cond { #if_true } else { #if_false } });
            }
        }
    }
}

impl ToTokens for Statement<Name> {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        match self {
            Self::Decl(vars, None) => {
                for (var, typ) in vars {
                    tokens.extend(quote! { let #var: #typ; });
                }
            }
            Self::Decl(vars, Some(expr)) => {
                let vars = vars
                    .iter()
                    .map(|(var, _)| ImpAtom::Ident(Target::variable(*var)))
                    .collect::<ImpAtomOrTuple<_>>();

                tokens.extend(quote! { let #vars = #expr; });
            }
            Self::Assign(vars, expr) => {
                let vars = vars
                    .iter()
                    .map(|(var, _)| ImpAtom::Ident(*var))
                    .collect::<ImpAtomOrTuple<_>>();
                tokens.extend(quote! { #vars = #expr; });
            }
            Self::NodeReset(state) => {
                let state = Target::node(*state);
                tokens.extend(quote! { #state.reset(); });
            }
            Self::IfThenElse {
                cond,
                if_true,
                if_false,
            } => {
                if !if_true.statements.is_empty() || !if_false.statements.is_empty() {
                    if if_true.statements.is_empty() {
                        tokens.extend(quote! {
                            if !#cond  { #if_false }
                        });
                    } else if if_false.statements.is_empty() {
                        tokens.extend(quote! {
                            if #cond { #if_true }
                        });
                    } else {
                        tokens.extend(quote! {
                            if #cond { #if_true } else { #if_false }
                        });
                    }
                }
            }
            Self::Noop => (),
        }
    }
}

impl ToTokens for Block<Name> {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        for stmt in &self.statements {
            stmt.to_tokens(tokens);
        }
    }
}

impl NodeBody<Name> {
    fn field_tokens(&self) -> pm2::TokenStream {
        let fields = self
            .state()
            .iter()
            .map(|(state, field)| match field {
                NodeFieldType::Node(name) => {
                    let name = ImpNode::compiled_name_of(*name);
                    quote! { #state: #name }
                }
                NodeFieldType::State(typ, _) => {
                    quote! { #state: #typ }
                }
            })
            .collect::<Vec<_>>();

        quote! { #(#fields),* }
    }

    fn init_tokens(&self) -> pm2::TokenStream {
        let tokens = self
            .state()
            .iter()
            .map(|(state, field)| match field {
                NodeFieldType::Node(name) => {
                    let name = ImpNode::compiled_name_of(*name);
                    quote! { #state: #name::new() }
                }
                NodeFieldType::State(typ, init) => {
                    let init = init.unwrap_or_else(|| typ.default_value());
                    quote! { #state: #init }
                }
            })
            .collect::<Vec<_>>();

        quote! { #(#tokens),* }
    }
}

impl ImpNode<Name> {
    fn compiled_name_of(name: Name) -> pm2::Ident {
        pm2::Ident::new(&format!("node_{name}"), pm2::Span::call_site())
    }
    fn compiled_name(&self) -> pm2::Ident {
        Self::compiled_name_of(self.name())
    }

    fn step_tokens(&self) -> pm2::TokenStream {
        let body = self.body().step();

        let inputs = self
            .inputs()
            .iter()
            .map(|(ident, typ)| {
                quote! { #ident: #typ }
            })
            .collect::<Vec<_>>();

        let output_typ = self
            .outputs()
            .iter()
            .map(|(_, typ)| *typ)
            .collect::<ExprType>();

        let return_stmt = self
            .outputs()
            .iter()
            .map(|(var, _)| *var)
            .collect::<Vec<_>>();
        let ret = quote! { #(#return_stmt),* };
        let ret = if return_stmt.len() == 1 {
            ret
        } else {
            quote! { (#ret) }
        };

        quote! {
            pub fn step(&mut self, #(#inputs),*) -> #output_typ {
                #body
                #ret
            }
        }
    }
}

impl ToTokens for ImpNode<Name> {
    fn to_tokens(&self, tokens: &mut pm2::TokenStream) {
        let name = self.compiled_name();
        let decl = self.body().field_tokens();
        let init = self.body().init_tokens();
        let step_fn = self.step_tokens();
        let reset = self.body().make_reset_statements();

        tokens.extend(quote! {
            #[allow(non_camel_case_types)]
            pub struct #name {
                #decl
            }

            impl #name {
                pub fn new() -> Self {
                    Self {
                        #init
                    }
                }

                #step_fn

                pub fn reset(&mut self) {
                    #reset
                }
            }
        });
    }
}

impl ToTokens for ImpFile<Name> {
    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        for node in self.nodes() {
            node.to_tokens(tokens);
        }
    }
}
