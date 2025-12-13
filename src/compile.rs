use proc_macro2::{self as pm2, TokenStream};
use quote::{ToTokens, TokenStreamExt, quote};

use crate::{
    ast::{BinOp, Ident, Literal, NodeSignature, SpannedIdent, UnOp, Var, VarType},
    tast::{ExprType, TypedEquation, TypedExpr, TypedExprVariant, TypedFile, TypedNode},
};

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

impl ToTokens for Ident {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        tokens.append(pm2::Ident::new(
            &format!("v_{self}"),
            pm2::Span::call_site(),
        ));
    }
}

impl ToTokens for SpannedIdent<'_> {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.ident().to_tokens(tokens);
    }
}

impl ToTokens for Var<'_> {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let name = self.name();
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
            Self::Plus => tokens.append(pm2::Punct::new('+', proc_macro2::Spacing::Alone)),
            Self::Minus => tokens.append(pm2::Punct::new('-', proc_macro2::Spacing::Alone)),
            Self::Mul => tokens.append(pm2::Punct::new('*', proc_macro2::Spacing::Alone)),
            Self::Div => tokens.append(pm2::Punct::new('/', proc_macro2::Spacing::Alone)),
            Self::Mod => tokens.append(pm2::Punct::new('%', proc_macro2::Spacing::Alone)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct StateField {
    pub name: pm2::Ident,
    pub typ: TokenStream,
    pub init: TokenStream,
    pub reset: TokenStream,
}

impl StateField {
    pub fn new(name: pm2::Ident, typ: TokenStream, init: TokenStream, reset: TokenStream) -> Self {
        Self {
            name,
            typ,
            init,
            reset,
        }
    }
    pub fn name(&self) -> &pm2::Ident {
        &self.name
    }
    pub fn typ(&self) -> &TokenStream {
        &self.typ
    }
    pub fn init_expr(&self) -> &TokenStream {
        &self.init
    }
    pub fn reset_expr(&self) -> &TokenStream {
        &self.reset
    }
}

#[derive(Clone, Debug)]
pub struct NodeState {
    fields: Vec<StateField>,
    stmts: TokenStream,
    init: usize,
}

impl NodeState {
    pub fn new() -> Self {
        Self {
            fields: vec![],
            stmts: TokenStream::new(),
            init: 0,
        }
    }

    fn make_field_name(&self) -> (pm2::Ident, TokenStream) {
        let id = pm2::Ident::new(&format!("s{}", self.fields.len()), pm2::Span::call_site());
        let id_tokens = quote! { self.#id };

        (id, id_tokens)
    }

    pub fn new_simple_field(
        mut self,
        typ: &ExprType,
        init: Option<TokenStream>,
    ) -> (Self, TokenStream) {
        let (id, id_tokens) = self.make_field_name();

        let reset = init
            .as_ref()
            .map(|init| quote! { #id_tokens = #init; })
            .unwrap_or_default();
        let field = StateField::new(
            id,
            typ.to_token_stream(),
            init.unwrap_or_else(|| quote! { Default::default() }),
            reset,
        );
        self.fields.push(field);

        (self, id_tokens)
    }

    pub fn eventually(mut self, expr: TokenStream) -> Self {
        self.stmts.extend(expr);
        self
    }

    pub fn new_node_field(mut self, node_struct: &pm2::Ident) -> (Self, TokenStream) {
        let (id, id_tokens) = self.make_field_name();

        let reset = quote! { #id_tokens.reset(); };
        let field = StateField::new(
            id,
            node_struct.to_token_stream(),
            quote! { #node_struct::new() },
            reset,
        );
        self.fields.push(field);

        (self, id_tokens)
    }

    fn fields(&self) -> &[StateField] {
        &self.fields[self.init..]
    }

    pub fn eventual_stmts(&self) -> &TokenStream {
        &self.stmts
    }

    pub fn substate<F, U>(self, f: F) -> (Self, U)
    where
        F: FnOnce(Self) -> (Self, U),
    {
        let num_fields = self.fields.len();
        let substate = Self {
            fields: self.fields,
            stmts: TokenStream::new(),
            init: num_fields,
        };
        let (substate, result) = f(substate);

        let mut stmts = self.stmts;
        stmts.extend(substate.stmts);
        (
            Self {
                fields: substate.fields,
                stmts,
                init: self.init,
            },
            result,
        )
    }

    pub fn field_exprs(&self) -> Vec<TokenStream> {
        self.fields()
            .iter()
            .map(|StateField { name, typ, .. }| quote! { #name: #typ })
            .collect()
    }

    pub fn init_exprs(&self) -> Vec<TokenStream> {
        self.fields()
            .iter()
            .map(|StateField { name, init, .. }| quote! { #name: #init })
            .collect()
    }

    pub fn reset_exprs(&self) -> TokenStream {
        self.fields()
            .iter()
            .fold(TokenStream::new(), |accum, StateField { reset, .. }| {
                quote! { #accum #reset }
            })
    }
}

impl<'i> TypedExpr<'i> {
    pub fn compile(&self, state: NodeState) -> (NodeState, TokenStream) {
        match self.variant() {
            TypedExprVariant::Lit(lit) => (state, quote! { #lit }),
            TypedExprVariant::Ident(ident) => (state, quote! { #ident }),
            TypedExprVariant::BinOp(BinOp::Arrow, lhs, rhs) => {
                let (state, guard) =
                    state.new_simple_field(&VarType::Bool.into(), Some(quote! { true }));

                let (state, lhs_tokens) = lhs.compile(state);
                let (state, rhs_tokens) = rhs.compile(state);
                (
                    state,
                    quote! { if core::mem::replace(&mut #guard, false) { #lhs_tokens } else { #rhs_tokens} },
                )
            }
            TypedExprVariant::UnOp(UnOp::Pre, expr) => {
                let (state, var) = state.new_simple_field(expr.typ(), None);
                let (state, tokens) = expr.compile(state);
                let state = state.eventually(quote! { #var = #tokens; });
                (state, var)
            }
            TypedExprVariant::IfThenElse(cond, if_true, if_false) => {
                let (state, cond_tokens) = cond.compile(state);
                let (state, if_true_tokens) = if_true.compile(state);
                let (state, if_false_tokens) = if_false.compile(state);
                (
                    state,
                    quote! {
                        {
                            // TODO remove eager evaluation when there are no side effects
                            let tmp_true = #if_true_tokens;
                            let tmp_false = #if_false_tokens;
                            if #cond_tokens { tmp_true } else { tmp_false }
                        }
                    },
                )
            }
            TypedExprVariant::NodeApp(name, args) => {
                let node_name = NodeSignature::compiled_name_of(name.ident());
                let (state, node_state) = state.new_node_field(&node_name);
                let (state, unpacking, args_tokens) = Self::compile_args(args, state);

                (
                    state,
                    quote! { { #unpacking #node_state.step(#(#args_tokens),*) } },
                )
            }
            TypedExprVariant::BuiltinCall(_name, body, args) => {
                let (state, unpacking, args_tokens) = Self::compile_args(args, state);
                let compiled_body = body(&args_tokens);

                (state, quote! { { #unpacking #compiled_body } })
            }
            TypedExprVariant::UnOp(op, expr) => {
                let (state, tokens) = expr.compile(state);
                (state, quote! { #op #tokens })
            }
            TypedExprVariant::BinOp(op, lhs, rhs) => {
                let (state, lhs_tokens) = lhs.compile(state);
                let (state, rhs_tokens) = rhs.compile(state);
                if *op == BinOp::Impl {
                    (state, quote! { (!#lhs_tokens || #rhs_tokens) })
                } else {
                    (state, quote! { (#lhs_tokens #op #rhs_tokens) })
                }
            }
            TypedExprVariant::Tuple(tuple) => {
                let (state, tokens) =
                    tuple
                        .iter()
                        .fold((state, TokenStream::new()), |(state, mut tokens), expr| {
                            let (state, expr_tokens) = expr.compile(state);
                            tokens.extend(expr_tokens);
                            tokens.append(pm2::Punct::new(',', proc_macro2::Spacing::Joint));
                            (state, tokens)
                        });
                (state, quote! { (#tokens) })
            }
        }
    }

    fn compile_args(
        args: &[TypedExpr<'i>],
        state: NodeState,
    ) -> (NodeState, TokenStream, Vec<TokenStream>) {
        let (state, unpacking, args_tokens, _) = args.iter().fold(
            (state, TokenStream::new(), vec![], 0),
            |(state, unpacking, mut tokens, cnt), arg| {
                let (state, arg_tokens) = arg.compile(state);
                let (unpacking, tokens, cnt) = if arg.typ().is_tuple() {
                    let tmp_vars = (cnt..cnt + arg.typ().tuple_len())
                        .map(|i| pm2::Ident::new(&format!("tmp{i}"), pm2::Span::call_site()))
                        .map(ToTokens::into_token_stream)
                        .collect::<Vec<_>>();

                    let unpacking = quote! { let (#(#tmp_vars),*) = #arg_tokens; };
                    tokens.extend(tmp_vars);

                    (unpacking, tokens, cnt + arg.typ().tuple_len())
                } else {
                    tokens.push(arg_tokens);
                    (unpacking, tokens, cnt)
                };
                (state, unpacking, tokens, cnt)
            },
        );
        (state, unpacking, args_tokens)
    }
}

impl<'i> TypedEquation<'i> {
    pub fn compile(&self, state: NodeState) -> (NodeState, TokenStream) {
        let (state, expr) = self.expr().compile(state);
        let lvalues = self.lvalues();
        (state, quote! { let (#(#lvalues),*) = #expr; })
    }
}

impl<'i> NodeSignature<'i> {
    pub fn compiled_name_of(name: &Ident) -> pm2::Ident {
        pm2::Ident::new(&format!("node_{name}"), pm2::Span::call_site())
    }
    pub fn compiled_name(&self) -> pm2::Ident {
        Self::compiled_name_of(self.name())
    }
}

impl<'i> TypedNode<'i> {
    pub fn compile(&self) -> TokenStream {
        let (state, body) = self.equations().iter().fold(
            (NodeState::new(), TokenStream::new()),
            |(state, mut tokens), equation| {
                state.substate(|state| {
                    let (state, eq_tokens) = equation.compile(state);

                    if !equation.reset_every().is_empty() {
                        let reset_exprs = state.reset_exprs();
                        let (state, guard) = equation.reset_every().iter().fold(
                            (state, vec![]),
                            |(state, mut tokens), expr| {
                                let (state, expr_tokens) = expr.compile(state);
                                tokens.push(expr_tokens);
                                (state, tokens)
                            },
                        );
                        tokens.extend(quote! { if #(#guard)||* { #reset_exprs } #eq_tokens });
                        (state, tokens)
                    } else {
                        tokens.extend(eq_tokens);
                        (state, tokens)
                    }
                })
            },
        );

        let ident = self.signature().compiled_name();

        let input_args = self.input_args();

        let output_types = self
            .output_args()
            .iter()
            .map(|arg| arg.typ())
            .collect::<ExprType>();

        let update_exprs = state.eventual_stmts();
        let ret_exprs = self
            .output_args()
            .iter()
            .map(|arg| {
                let name = arg.spanned_name();
                quote! { #name }
            })
            .collect::<Vec<_>>();

        let fields = state.field_exprs();
        let init_exprs = state.init_exprs();
        let reset_exprs = state.reset_exprs();

        quote! {
            #[allow(non_camel_case_types)]
            pub struct #ident { #(#fields),* }
            impl #ident {
                pub fn new() -> Self {
                    Self { #(#init_exprs),* }
                }
                pub fn reset(&mut self) {
                    #reset_exprs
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

pub fn generate_main(main_node: &NodeSignature<'_>) -> TokenStream {
    let node_name = main_node.compiled_name();

    let input_args = main_node.input_args();
    let input_args = format!("#inputs: {}", quote! { #(#input_args),* });
    let output_args = main_node.output_args();
    let output_args = format!("#outputs: {}", quote! { #(#output_args),* });

    let input_names = main_node
        .input_args()
        .iter()
        .map(|var| var.name())
        .collect::<Vec<_>>();
    let parse_exprs = main_node
        .input_args()
        .iter()
        .map(|var| match var.typ() {
            VarType::Int => (var.name(), quote! { inputs.parse_int() }),
            VarType::Float => (var.name(), quote! { inputs.parse_float() }),
            VarType::Bool => (var.name(), quote! { inputs.parse_bool() }),
        })
        .map(|(name, expr)| {
            quote! {
                let #name = loop {
                    match #expr {
                        Ok(input) => break input,
                        Err(Signal::Quit | Signal::EOF) => std::process::exit(0),
                        Err(Signal::Reset) => {
                            node.reset();
                            println!("#Node reset");
                        }
                    }
                };
            }
        })
        .collect::<Vec<_>>();

    quote! {

        pub fn main() {
            let mut inputs = InputStream::new();
            let mut node = #node_name::new();
            let is_terminal = inputs.is_terminal();

            println!(#input_args);
            println!(#output_args);

            for i in 0.. {
                if is_terminal {
                    println!("#step {}", i+1);
                }
                #(#parse_exprs)*
                let output = node.step(#(#input_names),*);
                println!("{output:?}");
            }
        }

        pub enum Signal {
            Reset,
            Quit,
            EOF,
        }

        pub struct InputStream {
            stdin: std::io::StdinLock<'static>,
            aux_buf: [u8; 32],
        }

        #[allow(unused)]
        impl InputStream {
            pub fn new() -> Self {
                Self {
                    stdin: std::io::stdin().lock(),
                    aux_buf: [0; 32],
                }
            }

            pub fn is_terminal(&self) -> bool {
                std::io::IsTerminal::is_terminal(&self.stdin)
            }

            fn parse_token(&self, l: usize) -> Result<&str, Signal> {
                if let Ok(t) = str::from_utf8(&self.aux_buf[..l]) {
                    if t.starts_with('q') || t == "#q" || t == "#quit" {
                        Err(Signal::Quit)
                    } else if t == "#reset" {
                        Err(Signal::Reset)
                    } else {
                        Ok(t)
                    }
                } else {
                    eprintln!("invalid UTF-8 token");
                    std::process::exit(2);
                }
            }

            pub fn next_token(&mut self) -> Result<&str, Signal> {
                let mut l = 0;
                loop {
                    let buf = std::io::BufRead::fill_buf(&mut self.stdin).expect("failed to read from stdin");
                    if buf.is_empty() {
                        if l == 0 {
                            return Err(Signal::EOF);
                        } else {
                            return self.parse_token(l);
                        };
                    } else {
                        let pos = buf
                            .iter()
                            .position(u8::is_ascii_whitespace)
                            .unwrap_or(buf.len());
                        if l + pos >= 32 {
                            eprintln!("input too long");
                            std::process::exit(2);
                        }
                        let buf_len = buf.len();
                        self.aux_buf[l..l + pos].copy_from_slice(&buf[..pos]);
                        std::io::BufRead::consume(&mut self.stdin, (pos + 1).min(buf_len));
                        l += pos;

                        if pos < buf_len && pos > 0 {
                            return self.parse_token(l);
                        }
                    }
                }
            }

            fn parse_float(&mut self) -> Result<f64, Signal> {
                let t = self.next_token()?;
                if let Ok(f) = t.parse() {
                    Ok(f)
                } else {
                    eprintln!("invalid float literal: {t}");
                    std::process::exit(2);
                }
            }

            fn parse_int(&mut self) -> Result<i64, Signal> {
                let t = self.next_token()?;
                if let Ok(i) = t.parse() {
                    Ok(i)
                } else {
                    eprintln!("invalid int literal: {t}");
                    std::process::exit(2);
                }
            }

            fn parse_bool(&mut self) -> Result<bool, Signal> {
                let t = self.next_token()?;
                if t == "0" || t.eq_ignore_ascii_case("f") || t.eq_ignore_ascii_case("false") {
                    Ok(false)
                } else if t == "1" || t.eq_ignore_ascii_case("t") || t.eq_ignore_ascii_case("true") {
                    Ok(true)
                } else {
                    eprintln!("invalid bool literal: {t}");
                    std::process::exit(2);
                }
            }
        }

    }
}
