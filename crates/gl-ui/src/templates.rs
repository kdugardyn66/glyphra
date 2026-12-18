//! New: the page of File › New (templates with their live thumbnails), shown on the start screen by
//! an editor page. Choosing a template opens a new document in a tab of Glyphra.

use dioxus::prelude::*;

#[component]
pub fn TemplatesPage() -> Element {
    let url = crate::editor::new_frame();
    rsx! {
        div { class: "page open-embedded",
            match url {
                Ok((id, u)) => rsx! {
                    iframe { class: "open-frame", "data-tab": "{id}", key: "{u}", src: "{u}" }
                },
                Err(e) => rsx! { p { class: "hint", "{e}" } },
            }
        }
    }
}
