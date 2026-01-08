use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use quote::ToTokens;
use tauri::{Emitter, Manager, Window};
use tauri_plugin_cli::CliExt;
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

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

#[tauri::command]
async fn frontend_ready(window: Window) {
    let args = window.state::<CliArgs>();
    if let Some(file) = &args.file {
        open_and_send_file(window.clone(), file.into());
    }
}

fn open_and_send_file_blocking(window: &Window, path: &Path) {
    match std::fs::read_to_string(&path) {
        Ok(content) => window.emit("file-data", &content).unwrap(),
        Err(err) => {
            window
                .dialog()
                .message(format!(
                    "Impossible d'ouvrir le fichier {}: {err}",
                    path.display()
                ))
                .kind(MessageDialogKind::Error)
                .title("Echec de l'ouverture")
                .parent(window)
                .show(move |_| {});
        }
    }
}

fn open_and_send_file(window: Window, path: PathBuf) {
    tauri::async_runtime::spawn_blocking(move || open_and_send_file_blocking(&window, &path));
}

#[derive(Default, Debug, Clone)]
struct CliArgs {
    file: Option<String>,
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::new().build())
        .plugin(tauri_plugin_cli::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![compile, frontend_ready])
        .setup(|app| {
            let mut args = CliArgs::default();

            match app.cli().matches() {
                Ok(matches) => {
                    if let Some(arg) = matches.args.get("file") {
                        if let Some(path) = arg.value.as_str() {
                            args.file = Some(path.to_owned());
                        } else if !arg.value.is_null() {
                            log::warn!("Ignoring invalid value for CLI arg 'file': {}", arg.value);
                        }
                    }
                }
                Err(err) => {
                    log::warn!("Failed to parse CLI args: {err}");
                }
            }
            app.manage(args);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                let app = window.app_handle().clone();
                match &paths[..] {
                    [path] => {
                        let window = window.clone();
                        let path = path.clone();
                        app.dialog()
                            .message(format!("Voulez-vous ouvrir {}?", path.display()))
                            .kind(MessageDialogKind::Info)
                            .buttons(MessageDialogButtons::YesNo)
                            .title("Ouvrir un fichier")
                            .parent(&window)
                            .show_with_result(|res| {
                                if res == MessageDialogResult::Yes {
                                    open_and_send_file(window, path);
                                }
                            })
                    }
                    _ => (),
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
