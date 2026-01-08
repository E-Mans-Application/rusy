use leptos::html::Div;
use leptos::prelude::*;
use leptos::web_sys;
use rusy_demo_common::{Error, ErrorDescription, LineColLocation, Warnings};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = initAceEditor)]
    fn init_ace_editor(
        el: web_sys::HtmlElement,
        lang: &str,
        read_only: bool,
        on_update: &Closure<dyn Fn(String)>,
    );

    #[wasm_bindgen(js_name = updateAceContent)]
    fn update_ace_content(el: web_sys::HtmlElement, new_content: &str);

    #[wasm_bindgen(js_name = setAnnotations)]
    fn set_ace_annotations(el: web_sys::HtmlElement, annotations: JsValue);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AnnotationKind {
    Error,
    Warning,
    Info,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Annotation {
    pub kind: AnnotationKind,
    pub loc: LineColLocation,
    pub message: String,
}

impl Annotation {
    pub fn from_error_desc(error: ErrorDescription, level: AnnotationKind) -> Self {
        Self {
            kind: level,
            loc: error.span,
            message: error.message,
        }
    }

    pub fn from_error(error: Error, level: AnnotationKind) -> Vec<Self> {
        std::iter::once(Self::from_error_desc(error.main, level))
            .chain(
                error
                    .hints
                    .into_iter()
                    .map(|hint| Self::from_error_desc(hint, AnnotationKind::Info)),
            )
            .collect()
    }

    pub fn from_warnings(warnings: Warnings) -> Vec<Self> {
        warnings
            .0
            .into_iter()
            .flat_map(|warning| Self::from_error(warning, AnnotationKind::Warning))
            .collect()
    }
}

#[component]
pub fn AceEditor(
    #[prop(into)] language: String,
    #[prop(into)] content: Signal<String>,
    #[prop(into, optional)] annotations: Signal<Vec<Annotation>>,
    on_update: impl Fn(String) + 'static,
    read_only: bool,
    #[prop(into, optional)] class: String,
) -> impl IntoView {
    let editor_ref = NodeRef::<Div>::new();
    let is_init = RwSignal::new(false);
    let on_update = StoredValue::new_local(on_update);

    Effect::new(move || {
        if let Some(div_ref) = editor_ref.get() {
            let cb =
                Closure::new(move |new_content: String| on_update.with_value(|f| f(new_content)));
            init_ace_editor(div_ref.into(), &language, read_only, &cb);
            cb.forget();

            is_init.set(true);
        }
    });

    Effect::new(move || {
        if is_init.get() {
            if let Some(div_ref) = editor_ref.get() {
                update_ace_content(div_ref.into(), &content.read());
            }
        }
    });

    Effect::new(move || {
        if is_init.get() {
            if let Some(div_ref) = editor_ref.get() {
                let annotations = annotations.read();
                set_ace_annotations(
                    div_ref.into(),
                    serde_wasm_bindgen::to_value(&*annotations).unwrap(),
                );
            }
        }
    });

    view! { <div class=class node_ref=editor_ref></div> }
}
