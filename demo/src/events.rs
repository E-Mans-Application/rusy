use js_sys::Function;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"])]
    async fn listen(name: &str, handler: &Closure<dyn FnMut(JsValue)>) -> JsValue;
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Event<T> {
    event: String,
    payload: T,
}

#[derive(Debug)]
pub struct ListenGuard {
    _handler: Closure<dyn FnMut(JsValue)>,
    unlisten: Function,
}

impl ListenGuard {
    fn new(handler: Closure<dyn FnMut(JsValue)>, unlisten: JsValue) -> Self {
        Self {
            _handler: handler,
            unlisten: Function::from(unlisten),
        }
    }

    fn unlisten_ref(&self) {
        self.unlisten.call0(&JsValue::NULL).unwrap();
    }
}

impl Drop for ListenGuard {
    fn drop(&mut self) {
        self.unlisten_ref();
    }
}

pub async fn listen_file_data<F>(mut handler: F) -> ListenGuard
where
    F: FnMut(String) + 'static,
{
    let closure = Closure::new(move |value: JsValue| {
        let value = serde_wasm_bindgen::from_value::<Event<String>>(value)
            .unwrap()
            .payload;
        handler(value)
    });
    let unlisten = listen("file-data", &closure).await;

    ListenGuard::new(closure, unlisten)
}
