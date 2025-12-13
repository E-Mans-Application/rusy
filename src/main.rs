use std::path::PathBuf;

use clap::{CommandFactory, Parser};
use owo_colors::OwoColorize;
use pest::Span;
use quote::quote;
use rusy_lib::{
    Error,
    ast::{FileAst, SpannedIdent},
    compile::generate_main,
    parser::Parse,
    tast::Function,
    typing::FileEnv,
};

#[derive(Parser, Debug)]
pub struct Arguments {
    #[arg(short, long)]
    file: Option<PathBuf>,
    #[arg(short, long)]
    output: Option<PathBuf>,
    #[arg(short = 'n', long)]
    main_node: Option<String>,
    #[arg(long)]
    parse_only: bool,
    #[arg(long)]
    type_only: bool,
    #[arg(short, long)]
    verbose: bool,
    input: Option<String>,
}

const ERR_GENERAL: i32 = 1;
const ERR_USAGE: i32 = 64;
const ERR_NO_INPUT: i32 = 66;
const ERR_IO: i32 = 74;

macro_rules! fallible {
    ($w: expr, $code: expr, $err: ident => $($arg:tt)*) => {
        match $w {
            Ok(result) => result,
            Err($err) => {
                eprintln!($($arg)*);
                std::process::exit($code);
            }
        }
    };
    ($w: expr, $err: ident => $($arg:tt)*) => {
        fallible!($w, ERR_GENERAL, $err => $($arg)*)
    };
    ($w: expr) => {
        fallible!($w, ERR_GENERAL, err => "{err}")
    };
}

fn main() {
    let cli = Arguments::parse();
    let input = if let Some(file) = &cli.file {
        fallible!(std::fs::read_to_string(file), ERR_NO_INPUT, err =>
            "{}: cannot open file {}: {err}",
            "fatal".red().bold(),
            file.display()
        )
    } else if let Some(input) = cli.input {
        input
    } else {
        eprintln!("no input specified");
        eprintln!("{}", Arguments::command().render_help());
        std::process::exit(ERR_USAGE);
    };

    let ast = fallible!(FileAst::parse_str(&input));
    if cli.parse_only {
        return;
    }

    let (env, typed_ast) = fallible!(ast.typed_with_env(FileEnv::new().unwrap()));
    let main_node = fallible!(cli.main_node.as_ref().map_or(Ok(None), |node| {
        let str = format!("--main-node {node}");
        let span = Span::new(&str, 0, str.len()).unwrap();

        match env.find_app(&SpannedIdent::new((&**node).into(), span))? {
            Function::Builtin(_) => Err(Error::new(
                "the main node cannot be a builtin function",
                span,
            )),
            Function::Node(node) => Ok(Some(node.clone())),
        }
    }));

    let scheduled_ast = fallible!((|| typed_ast.validate()?.schedule())()).rewrite();
    if cli.verbose && !cli.type_only {
        eprintln!("--Typed AST:--");
        eprint!("{scheduled_ast}");
        eprintln!("--End of AST--");
    }
    if cli.type_only {
        println!("{scheduled_ast}");
        return;
    }

    let compiled_ast = scheduled_ast.compile();

    let compiled_ast = if let Some(main_node) = &main_node {
        let compiled_main_node = generate_main(main_node);
        quote! { #compiled_ast #compiled_main_node }
    } else {
        compiled_ast
    };

    if let Some(output) = &cli.output {
        fallible!(std::fs::write(output, compiled_ast.to_string()), ERR_IO, err =>
            "{}: cannot write output file {}: {err}",
            "fatal".red().bold(),
            output.display());
    } else {
        println!("{compiled_ast}");
    }
}
