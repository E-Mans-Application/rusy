use rusy_demo_common::{Error, Warnings};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = "invoke")]
    async fn invoke_infallible(cmd: &str, args: JsValue) -> JsValue;
}

#[derive(Debug, Serialize, Deserialize)]
struct CompileArgs<'a> {
    input: &'a str,
    #[serde(rename = "checkInit")]
    check_init: bool,
}

pub async fn invoke_compile(input: &str, check_init: bool) -> Result<(String, Warnings), Error> {
    let value = invoke(
        "compile",
        serde_wasm_bindgen::to_value(&CompileArgs { input, check_init }).unwrap(),
    )
    .await;

    match value {
        Ok(result) => Ok(serde_wasm_bindgen::from_value(result).unwrap()),
        Err(error) => Err(serde_wasm_bindgen::from_value(error).unwrap()),
    }
}

pub async fn invoke_ready() {
    invoke_infallible("frontend_ready", serde_wasm_bindgen::to_value(&()).unwrap()).await;
}
