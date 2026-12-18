//! Open: the Open file dialog, embedded in the page. Choosing a file opens it.

use dioxus::prelude::*;

#[component]
pub fn OpenPage() -> Element {
    let url = crate::editor::open_frame();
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
