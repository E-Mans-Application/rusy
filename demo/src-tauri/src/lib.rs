use std::{
    io::Write,
    process::{Command, Stdio},
};

use quote::ToTokens;

use rusy_demo_common::{Error, Warnings};
use rusy_lib::{analysis::AnalyzeOptions, ast::UntypedFile, parser::Parse};

trait CommandExt {
    fn headless(&mut self) -> &mut Self;
}

impl CommandExt for Command {
    #[cfg(windows)]
    fn headless(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        self.creation_flags(CREATE_NO_WINDOW)
    }

    #[cfg(not(windows))]
    fn headless(&mut self) -> &mut Self {
        self
    }
}

fn format_code(input: &str) -> String {
    let mut child = Command::new("rustfmt")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .headless()
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    drop(stdin);

    let output = child.wait_with_output().unwrap();

    if output.status.success() {
        String::from_utf8(output.stdout).unwrap()
    } else {
        input.to_string()
    }
}

#[tauri::command]
async fn compile(input: &str, check_init: bool) -> Result<(String, Warnings), Error> {
    let ast = UntypedFile::parse_str(input)?;
    let (_, warnings, ast) = ast.analyze(AnalyzeOptions { check_init })?;
    let ast = ast.compile();
    let code = ast.to_token_stream().to_string();
    let code = format_code(&code);

    Ok((code, warnings.into()))
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![compile])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
