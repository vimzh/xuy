//! App-level state, command routing, and Home.

mod clock;
mod guide;
pub(crate) mod performance;
#[cfg(target_os = "macos")]
mod window_chrome;

use dioxus::desktop::use_muda_event_handler;
use dioxus::prelude::*;
use std::io;
use std::path::{Path, PathBuf};

use crate::commands::{self, native, palette};
use crate::notebook::{display_name, locations, picker, switcher::NotebookSwitcher};
use crate::settings::{
    self, cursor, font_size::FontPreference, page_width, scene, theme, writing_style, zoom,
};
use crate::ui::Button;
use crate::workspace::{self, session, terminal};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChooseFolder {
    Open,
    NewNote,
    NewNotebook,
    AddNotebook,
}

fn unavailable_location(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory | io::ErrorKind::InvalidInput
    )
}

#[component]
pub(crate) fn App() -> Element {
    let (appearance, dark) = theme::use_appearance();
    let scenes = use_signal(scene::ScenePreferences::load);
    let (zoom, set_zoom) = zoom::use_zoom_shortcuts();
    let scale = f64::from(zoom()) / 100.0;
    let mut opened = use_signal(|| None::<workspace::OpenNotebook>);
    let mut remember_session = use_signal(|| true);
    let mut chrome_hidden = use_signal(|| false);
    #[cfg(target_os = "macos")]
    {
        let workspace_open = use_memo(move || opened.read().is_some());
        window_chrome::use_titlebar(workspace_open, chrome_hidden);
    }
    let mut pending = use_signal(|| None::<workspace::OpenNotebook>);
    let mut palette_command = use_signal(|| None::<&'static str>);
    let mut page_actions = use_signal(commands::PageActions::default);
    let mut terminal_state = use_signal(terminal::State::default);
    let mut command_open = use_signal(|| false);
    let busy = use_signal(|| false);
    let page_width = use_signal(page_width::PageWidth::load);
    let mut edit_in_preview = use_signal(native::load_preview_editing);
    let cursor = cursor::use_cursor_options();
    let settings_font = use_signal(|| FontPreference::Settings.load());
    let markdown_font = use_signal(|| FontPreference::Markdown.load());
    let writing_style = use_signal(writing_style::WritingStyle::load);
    let mut settings_open = use_signal(|| false);
    let mut guide_open = use_signal(|| false);
    let mut picker_open = use_signal(|| false);
    let saved = use_signal(locations::load_saved);
    let recent = use_signal(locations::load_recent);
    let mut show_performance = use_signal(|| false);
    let mut opening = use_signal(|| true);
    let mut error = use_signal(|| None::<String>);
    let mut unavailable = use_signal(|| None::<PathBuf>);
    use_future(move || async move {
        let restored = async {
            if let Some(session) = session::load()? {
                let path = session.root.clone();
                match workspace::OpenNotebook::restore(session).await {
                    Ok(notebook) => return Ok(Some(notebook)),
                    Err(failure) if unavailable_location(&failure) => {
                        unavailable.set(Some(path));
                        picker_open.set(true);
                    }
                    Err(failure) => return Err(failure),
                }
            }
            Ok(None)
        }
        .await;
        match restored {
            Ok(Some((notebook, warning))) => {
                opened.set(Some(notebook));
                error.set(warning);
            }
            Ok(None) => {}
            Err(failure) => error.set(Some(format!(
                "Could not restore the last notebook. {failure}"
            ))),
        }
        opening.set(false);
    });
    use_effect(move || {
        if let Some(notebook) = opened.read().as_ref()
            && let Err(failure) = locations::record_open(recent, notebook.root())
        {
            error.set(Some(format!(
                "Could not save recently opened notebooks. {failure}"
            )));
        }
    });
    let icons = asset!("/assets/hugeicons", AssetOptions::folder());
    let mono = asset!("/assets/ia-writer-mono", AssetOptions::folder());
    let writing_fonts = asset!("/assets/writing-fonts", AssetOptions::folder());
    let modal_open = use_memo(move || {
        settings_open() || guide_open() || picker_open() || opening() || command_open()
    });
    let commands_blocked = move || {
        *settings_open.peek()
            || *guide_open.peek()
            || *picker_open.peek()
            || *opening.peek()
            || pending.peek().is_some()
            || *busy.peek()
    };
    let mut activate = move |notebook: workspace::OpenNotebook| {
        let same_folder = opened
            .peek()
            .as_ref()
            .map(|current| current.root() == notebook.root());
        match same_folder {
            Some(false) => pending.set(Some(notebook)),
            Some(true) => remember_session.set(true),
            None => {
                remember_session.set(true);
                opened.set(Some(notebook));
            }
        }
    };
    let choose = move |action| async move {
        let add = action == ChooseFolder::AddNotebook;
        if *busy.peek()
            || pending.peek().is_some()
            || *opening.peek()
            || *settings_open.peek()
            || *guide_open.peek()
            || *picker_open.peek() != add
        {
            return;
        }
        let (title, start_new, can_create) = match action {
            ChooseFolder::Open => ("Open Markdown folder", false, true),
            ChooseFolder::NewNote => ("Choose a folder for the note", true, true),
            ChooseFolder::NewNotebook => ("Choose or create a notebook folder", false, true),
            ChooseFolder::AddNotebook => ("Choose an existing notebook folder", false, false),
        };
        opening.set(true);
        error.set(None);
        match workspace::pick_notebook(title, start_new, can_create).await {
            Ok(Some(notebook)) => {
                if matches!(
                    action,
                    ChooseFolder::NewNotebook | ChooseFolder::AddNotebook
                ) && let Err(failure) = locations::register(saved, notebook.root())
                {
                    error.set(Some(failure.to_string()));
                } else if !add {
                    unavailable.set(None);
                    activate(notebook);
                } else if opened
                    .peek()
                    .as_ref()
                    .is_some_and(|current| current.root() == notebook.root())
                {
                    remember_session.set(true);
                }
            }
            Ok(None) => {}
            Err(failure) => error.set(Some(failure.to_string())),
        }
        opening.set(false);
    };
    let open_listed = move |path: PathBuf, from_picker: bool| async move {
        if *opening.peek()
            || *busy.peek()
            || pending.peek().is_some()
            || *picker_open.peek() != from_picker
        {
            return;
        }
        opening.set(true);
        error.set(None);
        unavailable.set(None);
        match workspace::OpenNotebook::open(path.clone(), false).await {
            Ok(notebook) if notebook.root() == path => {
                if from_picker {
                    picker::close();
                }
                activate(notebook);
            }
            Ok(_) => {
                unavailable.set(Some(path));
                picker_open.set(true);
            }
            Err(failure) if unavailable_location(&failure) => {
                unavailable.set(Some(path));
                picker_open.set(true);
            }
            Err(failure) => error.set(Some(failure.to_string())),
        }
        opening.set(false);
    };
    let mut change_location = move |old: &Path, replacement: Option<&Path>| -> io::Result<()> {
        if replacement == Some(old) {
            return Ok(());
        }
        let forget_session = session::load()?.is_some_and(|session| session.root == old);
        locations::replace_location(saved, recent, old, replacement)?;
        if forget_session {
            session::clear();
        }
        if opened
            .peek()
            .as_ref()
            .is_some_and(|notebook| notebook.root() == old)
        {
            remember_session.set(false);
        }
        Ok(())
    };
    let locate = move |path: PathBuf| async move {
        if *opening.peek() || *busy.peek() || unavailable.peek().as_ref() != Some(&path) {
            return;
        }
        opening.set(true);
        error.set(None);
        match workspace::pick_notebook("Locate the notebook folder", false, false).await {
            Ok(Some(notebook)) => match change_location(&path, Some(notebook.root())) {
                Ok(()) => {
                    unavailable.set(None);
                    picker::close();
                    activate(notebook);
                }
                Err(failure) => error.set(Some(failure.to_string())),
            },
            Ok(None) => {}
            Err(failure) => error.set(Some(failure.to_string())),
        }
        opening.set(false);
    };
    let remove = move |path: PathBuf| {
        if *opening.peek() || *busy.peek() {
            return;
        }
        match change_location(&path, None) {
            Ok(()) => {
                if unavailable.peek().as_ref() == Some(&path) {
                    unavailable.set(None);
                }
                error.set(None);
            }
            Err(failure) => error.set(Some(failure.to_string())),
        }
    };
    let mut run_app_command = move |id: &str| match id {
        native::TOGGLE_PREVIEW_EDITING => {
            let enabled = !*edit_in_preview.peek();
            native::set_preview_editing(enabled);
            edit_in_preview.set(enabled);
        }
        native::SETTINGS => settings_open.set(true),
        native::DOCS => guide_open.set(true),
        native::NOTEBOOKS => {
            error.set(None);
            picker_open.set(true);
        }
        native::NEW_NOTE if opened.peek().is_none() => {
            spawn(choose(ChooseFolder::NewNote));
        }
        native::NEW_NOTEBOOK => {
            spawn(choose(ChooseFolder::NewNotebook));
        }
        native::OPEN_FOLDER => {
            spawn(choose(ChooseFolder::Open));
        }
        _ => {}
    };
    use_muda_event_handler(move |event| {
        let id = event.id().0.as_str();
        if id == native::TOGGLE_PERFORMANCE {
            show_performance.toggle();
        } else if id == native::COMMAND_BAR && *command_open.peek() {
            palette::close();
        } else if id == native::NOTEBOOKS && *picker_open.peek() && !*opening.peek() {
            picker::close();
        } else if id == native::TOGGLE_PREVIEW_EDITING
            || (!commands_blocked() && !*command_open.peek())
        {
            if id == native::COMMAND_BAR {
                command_open.set(true);
            } else {
                run_app_command(id);
            }
        }
    });
    let palette_closed = move |choice| {
        command_open.set(false);
        if let Some(id) = choice
            && !commands_blocked()
        {
            if let Some(option) = theme::appearance_for_id(id) {
                option.select(appearance);
            } else if let Some(width) = page_width::PageWidth::for_command(id) {
                width.set(page_width);
            } else if !writing_style::apply_style_command(id, writing_style)
                && !FontPreference::Settings.apply_command(id, settings_font)
                && !FontPreference::Markdown.apply_command(id, markdown_font)
                && !cursor::apply_cursor_command(id, cursor)
                && !scene::apply_scene_command(id, *dark.peek(), scenes)
            {
                let in_notebook = opened.peek().is_some();
                match id {
                    commands::ZOOM_IN => set_zoom.call(zoom::ZoomAction::In),
                    commands::ZOOM_OUT => set_zoom.call(zoom::ZoomAction::Out),
                    commands::RESET_ZOOM => set_zoom.call(zoom::ZoomAction::Reset),
                    terminal::OPEN if in_notebook => terminal_state.set(terminal::State::Visible),
                    terminal::MINIMIZE if in_notebook => {
                        terminal_state.set(terminal::State::Minimized)
                    }
                    terminal::CLOSE if in_notebook => terminal_state.set(terminal::State::Closed),
                    native::NEW_NOTE
                    | native::NEW_FOLDER
                    | native::HOME
                    | native::TOGGLE_SIDEBAR
                    | native::TOGGLE_PREVIEW
                    | native::TOGGLE_SPLIT
                    | native::SAVE
                    | commands::PREVIOUS_PAGE
                    | commands::NEXT_PAGE
                    | commands::INSERT_CODE_BLOCK
                        if in_notebook =>
                    {
                        palette_command.set(Some(id))
                    }
                    _ => run_app_command(id),
                }
            }
        }
    };
    let actions = [
        ("new", "N", "add-01"),
        ("open", "O", "folder-open"),
        ("notebooks", "P", "notebook-01"),
        ("settings", ",", "settings-01"),
        ("docs", "D", "book-open-01"),
    ];

    rsx! {
        document::Stylesheet { href: asset!("/assets/app.css") }
        document::Stylesheet { href: "{mono}/fonts.css" }
        document::Stylesheet { href: "{writing_fonts}/fonts.css" }
        if let Some((key, notebook)) = opened().map(|notebook| (format!("{:?}", notebook.root()), notebook)) {
            workspace::Workspace {
                key: "{key}",
                notebook_switcher: rsx! {
                    NotebookSwitcher {
                        current: notebook.root().to_path_buf(),
                        saved,
                        busy: busy() || modal_open() || pending.read().is_some(),
                        on_open: move |path| open_listed(path, false),
                        on_add: move |_| choose(ChooseFolder::NewNotebook),
                    }
                },
                opened: notebook, page_width, cursor, show_performance: show_performance(), zoom: scale,
                edit_in_preview: edit_in_preview(),
                markdown_font: markdown_font(), writing_style: writing_style(),
                busy, pending, error, modal_open, palette_command, page_actions, terminal_state, chrome_hidden, remember_session,
                on_switch: move |notebook| {
                    terminal_state.set(terminal::State::Closed);
                    page_actions.set(commands::PageActions::default());
                    chrome_hidden.set(false);
                    remember_session.set(true);
                    opened.set(Some(notebook));
                },
                on_home: move |_| {
                    terminal_state.set(terminal::State::Closed);
                    session::clear();
                    error.set(None);
                    page_actions.set(commands::PageActions::default());
                    chrome_hidden.set(false);
                    opened.set(None);
                },
            }
        } else {
            scene::LandingScene { dark: dark(), preferences: scenes() }
            div { class: "home-readouts",
                clock::StarterClock {}
                if show_performance() {
                    performance::PerformancePanel {}
                }
            }
            main { class: "landing", aria_label: "xuy", aria_busy: opening(),
                nav { aria_label: "Notebook actions",
                    for (label, shortcut, icon) in actions {
                        Button { key: "{label}",
                            aria_keyshortcuts: "Meta+{shortcut}",
                            disabled: opening(),
                            onclick: move |_| async move {
                                match label {
                                    "notebooks" => run_app_command(native::NOTEBOOKS),
                                    "settings" => settings_open.set(true),
                                    "docs" => guide_open.set(true),
                                    "new" => choose(ChooseFolder::NewNote).await,
                                    _ => choose(ChooseFolder::Open).await,
                                }
                            },
                            img { src: "{icons}/{icon}.svg", alt: "", width: "16", height: "16" }
                            span { "{label}" }
                            kbd { aria_hidden: true,
                                span { class: "command-key", "⌘" }
                                span { "{shortcut}" }
                            }
                        }
                    }
                }
                if let Some(message) = error() {
                    p { role: "alert", "{message}" }
                }
                if !recent.read().is_empty() {
                    section { class: "recent-notebooks", aria_labelledby: "recent-heading",
                        h2 { id: "recent-heading", "Recently Opened" }
                        ul { role: "list",
                            for path in recent() {
                                li { key: "{path:?}",
                                    Button {
                                        disabled: opening(),
                                        title: "{path.display()}",
                                        onclick: {
                                            let path = path.clone();
                                            move |_| open_listed(path.clone(), false)
                                        },
                                        img { src: "{icons}/folder-open.svg", alt: "", width: "16", height: "16" }
                                        span { "{display_name(&path)}" }
                                    }
                                }
                            }
                        }
                    }
                }
                p { class: "home-version", {concat!("v", env!("CARGO_PKG_VERSION"))} }
            }
        }
        if command_open() {
            palette::CommandBar {
                commands: {
                    let mut commands = commands::notebook_commands(opened.read().is_some(), page_actions());
                    if opened.read().is_some() { commands.extend(commands::terminal_commands(terminal_state())); }
                    commands.extend([
                        palette::Command::new(native::SETTINGS, "Settings…", "settings-01", "⌘,", "preferences"),
                        palette::Command::new(native::DOCS, "Using xuy", "book-open-01", "⌘D", "help docs guide"),
                    ]);
                    commands.extend(commands::settings(appearance(), page_width(), edit_in_preview()));
                    commands.extend(writing_style::style_commands(writing_style()));
                    commands.extend(FontPreference::Settings.commands(settings_font()));
                    commands.extend(FontPreference::Markdown.commands(markdown_font()));
                    commands.extend(cursor::cursor_commands(cursor().unwrap_or_default()));
                    commands.extend(scene::scene_commands(dark(), scenes()));
                    commands
                },
                on_close: palette_closed,
            }
        }
        if settings_open() {
            settings::Settings {
                cursor, page_width, appearance, dark, scenes, settings_font, markdown_font, writing_style,
                on_close: move |_| settings_open.set(false),
            }
        }
        if guide_open() {
            guide::UserGuide { on_close: move |_| guide_open.set(false) }
        }
        if picker_open() {
            picker::NotebookPicker {
                saved, busy: opening(), error: error(), unavailable: unavailable(),
                current: opened.read().as_ref().map(|notebook| notebook.root().to_path_buf()),
                on_open: move |path| open_listed(path, true),
                on_add: move |_| choose(ChooseFolder::AddNotebook),
                on_locate: locate,
                on_remove: remove,
                on_close: move |_| {
                    picker_open.set(false);
                    error.set(None);
                    unavailable.set(None);
                },
            }
        }
    }
}
