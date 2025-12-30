use std::path::PathBuf;

use clap::{CommandFactory, Parser, ValueEnum};
use owo_colors::OwoColorize;

use quote::{ToTokens, quote};
use rusy_lib::{
    ast::{FileAst, Span, SpannedName},
    code_gen::rust,
    parser::Parse,
};

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum, Debug, Default)]
enum WarningOption {
    #[default]
    On,
    Off,
    Error,
}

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
    #[arg(short = 'W', long, default_value = "on")]
    warnings: WarningOption,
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
        fallible!($w, ERR_GENERAL, err => "{}: {err}", "error".red().bold())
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

    let (env, warnings, typed_ast) = fallible!(ast.analyze());
    let main_node = fallible!(cli.main_node.as_ref().map_or(Ok(None), |node| {
        let str = format!("--main-node {node}");
        let span = Span::new(&str, 0, str.len()).unwrap();

        env.find_node(SpannedName::new((&**node).into(), span))
            .map(Some)
    }));

    if cli.warnings != WarningOption::Off {
        let has_warnings = !warnings.is_empty();
        for warning in warnings {
            eprintln!("{}: {warning}", "warning".yellow().bold());
        }
        if cli.warnings == WarningOption::Error && has_warnings {
            eprintln!(
                "{}: -Werror specified and warnings are present",
                "error".red().bold()
            );
            std::process::exit(ERR_GENERAL);
        }
    }

    if cli.verbose && !cli.type_only {
        eprintln!("--Typed AST:--");
        eprint!("{typed_ast}");
        eprintln!("--End of AST--");
    }
    if cli.type_only {
        println!("{typed_ast}");
        return;
    }

    let compiled_ast = typed_ast.compile();

    let compiled_ast = if let Some(main_node) = &main_node {
        let simulation = rust::generate_simulation(main_node);
        quote! { #compiled_ast #simulation }
    } else {
        compiled_ast.to_token_stream()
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
