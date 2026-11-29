//! The workspace sidebar's menu for switching and adding notebooks.

use std::path::PathBuf;

use dioxus::prelude::{dioxus_core::use_drop, *};

use crate::ui::Button;

use super::display_name;

#[component]
pub(crate) fn NotebookSwitcher(
    current: PathBuf,
    saved: Signal<Vec<PathBuf>>,
    busy: bool,
    on_open: EventHandler<PathBuf>,
    on_add: EventHandler<()>,
) -> Element {
    let mut bridge = use_signal(|| None::<document::Eval>);
    use_drop(move || {
        if let Some(bridge) = *bridge.peek() {
            let _ = bridge.send(());
        }
    });
    let notebooks = saved.read();
    let paths = std::iter::once(&current).chain(notebooks.iter().filter(|path| **path != current));
    let name = display_name(&current);

    rsx! {
        Button {
            id: "notebook-switcher",
            aria_label: "Notebooks, current notebook {name}",
            title: "{current.display()}",
            disabled: busy,
            popovertarget: "notebook-switcher-menu",
            onmounted: move |_| async move {
                let script = document::eval(include_str!("switcher.js"));
                bridge.set(Some(script));
                if let Err(error) = script.join::<()>().await {
                    eprintln!("Could not position the notebook switcher: {error}");
                }
            },
            img { src: asset!("/assets/hugeicons/notebook-01.svg"), class: "sidebar-entry-icon", alt: "" }
            span { class: "notebook-switcher-label",
                small { "Notebooks" }
                span { "{name}" }
            }
            img { src: asset!("/assets/hugeicons/arrow-up-01.svg"), width: "12", height: "12", alt: "" }
        }
        div { id: "notebook-switcher-menu", popover: "auto", role: "group", aria_label: "Switch notebooks",
            ul {
                for path in paths {
                    li { key: "{path:?}",
                        Button {
                            disabled: busy || path == &current,
                            aria_current: (path == &current).then_some("true"),
                            title: "{path.display()}",
                            popovertarget: "notebook-switcher-menu",
                            popovertargetaction: "hide",
                            onclick: {
                                let path = path.clone();
                                move |_| on_open.call(path.clone())
                            },
                            span { "{display_name(path)}" }
                            small { "{path.display()}" }
                        }
                    }
                }
            }
            Button {
                disabled: busy,
                popovertarget: "notebook-switcher-menu",
                popovertargetaction: "hide",
                onclick: move |_| on_add.call(()),
                "Add Notebook…"
            }
        }
    }
}
