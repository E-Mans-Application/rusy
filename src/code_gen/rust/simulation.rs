use proc_macro2 as pm2;
use quote::{ToTokens, quote};

use crate::ast::{Arg, NodeSignature, VarType, imperative::ImpNode};

impl ToTokens for Arg<'_> {
    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        let name = *self.name();
        let typ = self.typ();
        tokens.extend(quote! { #name: #typ });
    }
}

pub fn generate_simulation(main_node: &NodeSignature<'_>) -> pm2::TokenStream {
    let node_name = ImpNode::compiled_name_of(*main_node.name());

    let input_args = main_node.input_args();
    let input_args = format!("#inputs: {}", quote! { #(#input_args),* });
    let output_args = main_node.output_args();
    let output_args = format!("#outputs: {}", quote! { #(#output_args),* });

    let input_names = main_node
        .input_args()
        .iter()
        .map(|var| var.name().prefixed_var_name())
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
            let name = name.prefixed_var_name();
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
