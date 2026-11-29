//! Search and open saved notebooks from the keyboard or a click.

use std::path::PathBuf;

use dioxus::prelude::*;

use crate::ui::{Button, ButtonKind, Dialog, DialogScrim, close_dialog};

use super::display_name;

const DIALOG_ID: &str = "notebook-picker";

pub(crate) fn close() {
    close_dialog(DIALOG_ID);
}

fn matching_notebooks(saved: &[PathBuf], query: &str) -> Vec<PathBuf> {
    let query = query.to_lowercase();
    saved
        .iter()
        .filter(|path| {
            let label = path.to_string_lossy().to_lowercase();
            query.split_whitespace().all(|word| label.contains(word))
        })
        .cloned()
        .collect()
}

#[component]
pub(crate) fn NotebookPicker(
    saved: Signal<Vec<PathBuf>>,
    current: Option<PathBuf>,
    busy: bool,
    error: Option<String>,
    unavailable: Option<PathBuf>,
    on_open: EventHandler<PathBuf>,
    on_add: EventHandler<()>,
    on_locate: EventHandler<PathBuf>,
    on_remove: EventHandler<PathBuf>,
    on_close: EventHandler<()>,
) -> Element {
    let mut query = use_signal(String::new);
    let mut active = use_signal(|| 0usize);
    let matches = use_memo(move || matching_notebooks(&saved.read(), &query.read()));
    let options = matches.read();
    let selected = active().min(options.len().saturating_sub(1));
    let icons = asset!("/assets/hugeicons", AssetOptions::folder());
    let remove = move |path: PathBuf| {
        document::eval("document.getElementById('notebook-query')?.focus({preventScroll:true})");
        on_remove.call(path);
    };
    let on_key = move |event: KeyboardEvent| {
        if busy || event.is_composing() || !event.modifiers().is_empty() {
            return;
        }
        let options = matches.peek();
        let count = options.len();
        if count == 0 {
            return;
        }
        let index = (*active.peek()).min(count - 1);
        let next = match event.key() {
            Key::ArrowDown => (index + 1) % count,
            Key::ArrowUp => (index + count - 1) % count,
            Key::Enter if !event.is_auto_repeating() => {
                event.prevent_default();
                on_open.call(options[index].clone());
                return;
            }
            _ => return,
        };
        event.prevent_default();
        active.set(next);
        document::eval(&format!(
            "document.getElementById('notebook-option-{next}')?.scrollIntoView({{block: 'nearest'}})"
        ));
    };

    rsx! {
        document::Stylesheet { href: asset!("/assets/palette.css") }
        document::Stylesheet { href: asset!("/assets/notebook-picker.css") }
        Dialog { id: DIALOG_ID, class: "palette-panel", aria_label: "Notebooks", aria_modal: true, aria_busy: busy,
            scrim: DialogScrim { id: "notebook-scrim", focusable: "input, button:enabled" },
            on_close,
            div { class: "palette-search",
                img { src: "{icons}/search-01.svg", alt: "", width: "18", height: "18" }
                input {
                    id: "notebook-query",
                    aria_label: "Search notebooks",
                    autofocus: true, autocomplete: "off", spellcheck: false,
                    placeholder: "Search notebooks…", readonly: busy,
                    oninput: move |event| {
                        query.set(event.value());
                        active.set(0);
                        document::eval("document.getElementById('notebook-options')?.scrollTo(0, 0)");
                    },
                    onkeydown: on_key,
                }
                form { method: "dialog",
                    Button { kind: ButtonKind::Submit, disabled: busy, aria_label: "Close notebooks",
                        img { src: "{icons}/cancel-01.svg", alt: "", width: "16", height: "16" }
                    }
                }
            }
            if let Some(message) = error {
                p { class: "notebook-picker-error", role: "alert", "{message}" }
            }
            if let Some(path) = unavailable {
                section { class: "notebook-picker-error notebook-picker-recovery",
                    p { role: "alert", "Xuy couldn’t open this notebook at its saved location." }
                    small { "{path.display()}" }
                    div {
                        Button { disabled: busy,
                            onclick: { let path = path.clone(); move |_| on_locate.call(path.clone()) },
                            "Locate Folder…"
                        }
                        Button { disabled: busy,
                            onclick: move |_| remove(path.clone()),
                            "Remove from Xuy"
                        }
                    }
                }
            }
            ul { id: "notebook-options", class: "palette-options", aria_label: "Saved notebooks",
                for (index, path) in options.iter().enumerate() {
                    li { key: "{path:?}",
                        Button {
                            id: "notebook-option-{index}",
                            disabled: busy,
                            title: "{path.display()}",
                            "data-selected": selected == index,
                            aria_current: (current.as_ref() == Some(path)).then_some("true"),
                            onclick: { let path = path.clone(); move |_| on_open.call(path.clone()) },
                            img { src: "{icons}/notebook-01.svg", alt: "", width: "18", height: "18" }
                            span { class: "notebook-picker-label",
                                span { "{display_name(path)}" }
                                small { "{path.display()}" }
                            }
                            if current.as_ref() == Some(path) {
                                span { class: "notebook-picker-current", aria_hidden: true, "✓" }
                            }
                        }
                        Button { class: "notebook-picker-remove", disabled: busy,
                            aria_label: "Remove {path.display()} from Xuy",
                            title: "Remove from Xuy (keeps files on disk)",
                            onclick: { let path = path.clone(); move |_| remove(path.clone()) },
                            img { src: "{icons}/remove-01.svg", alt: "", width: "14", height: "14" }
                        }
                    }
                }
            }
            if let Some(path) = options.get(selected) {
                span { class: "palette-announcement", role: "status", "{path.display()}" }
            } else {
                p { class: "palette-empty", role: "status",
                    if saved.read().is_empty() { "No saved notebooks." } else { "No matching notebooks." }
                }
            }
            footer { class: "notebook-picker-footer",
                Button { class: "palette-action", disabled: busy,
                    onclick: move |_| {
                        query.set(String::new());
                        active.set(0);
                        document::eval("
                            const search = document.getElementById('notebook-query');
                            if (search) {
                                search.value = '';
                                search.focus({ preventScroll: true });
                            }
                            document.getElementById('notebook-options')?.scrollTo(0, 0);
                        ");
                        on_add.call(());
                    },
                    img { src: "{icons}/add-01.svg", alt: "", width: "18", height: "18" }
                    "Add Folder…"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_notebooks_by_name_and_parent_folder() {
        let saved = ["/Work/Café", "/Personal/Café", "/Work/Journal"].map(PathBuf::from);
        assert_eq!(
            matching_notebooks(&saved, "CAFÉ  work"),
            vec![saved[0].clone()]
        );
        assert_eq!(
            matching_notebooks(&saved, "café"),
            vec![saved[0].clone(), saved[1].clone()]
        );
        assert_eq!(matching_notebooks(&saved, " "), saved);
    }
}
