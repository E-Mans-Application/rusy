use crate::commands::{invoke_compile, invoke_ready};
use crate::editor::{AceEditor, Annotation, AnnotationKind};
use crate::events::listen_file_data;
use leptos::prelude::*;
use leptos::reactive::spawn_local;
use leptos_use::use_debounce_fn_with_arg;

#[component]
pub fn App() -> impl IntoView {
    let check_init = RwSignal::new(true);
    let lustre_input = RwSignal::new(String::new());
    let annotations = RwSignal::new(vec![]);
    let compiled_rust = LocalResource::new(move || async move {
        let input = lustre_input.read();
        if input.is_empty() {
            annotations.set(vec![]);
            String::new()
        } else {
            match invoke_compile(&input, check_init.get()).await {
                Ok((code, warnings)) => {
                    annotations.set(Annotation::from_warnings(warnings));
                    code
                }
                Err(err) => {
                    annotations.set(Annotation::from_error(err, AnnotationKind::Error));
                    "Compilation failed".to_string()
                }
            }
        }
    });

    let update_code = use_debounce_fn_with_arg(move |new_input| lustre_input.set(new_input), 500.0);
    let open_file_guard = StoredValue::new_local(None);

    Effect::new(move || {
        spawn_local(async move {
            let guard = listen_file_data(move |event| lustre_input.set(event)).await;
            open_file_guard.set_value(Some(guard));

            invoke_ready().await;
        });
    });

    view! {
        <main class="container">

            <div class="center">
                <input type="checkbox" id="check_init" prop:checked=check_init on:change:target=move |ev| check_init.set(ev.target().checked()) />
                <label for="check_init">"Vérifier l'initialisation"</label>
            </div>

            <div class="row greedy">

                <div class="column greedy full-h padded" style="border-right: 1px solid black;">
                    <AceEditor
                        content=lustre_input
                        annotations=annotations
                        on_update=move |new_input| { update_code(new_input); }
                        language="lustre"
                        read_only=false
                        class="greedy full-h"
                    />
                </div>

                <div class="column greedy full-h padded">
                    <Suspense
                        fallback=move || view! { <p>"Compiling..."</p> }
                    >
                        {move || Suspend::new(async move {
                            let output = compiled_rust.await;
                            view! {
                                <AceEditor
                                    content=output
                                    on_update=|_| {}
                                    language="rust"
                                    read_only=true
                                    class="greedy full-h"
                                />
                            }
                        })}
                    </Suspense>
                </div>
            </div>
        </main>
    }
}
