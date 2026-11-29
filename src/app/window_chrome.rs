//! Synchronizes the native macOS title bar with Home and notebook views.

use dioxus::desktop::{
    tao::{platform::macos::WindowExtMacOS, window::Window},
    use_window,
};
use dioxus::prelude::*;
use objc2_app_kit::{NSWindow, NSWindowButton, NSWindowTitleVisibility};

pub(super) fn use_titlebar(workspace_open: Memo<bool>, hidden: Signal<bool>) {
    let window = use_window().window.clone();
    let layout = window.clone();
    // The window outlives keyed notebooks, so switching between them keeps the same layout.
    use_effect(move || {
        let workspace_open = workspace_open();
        layout.set_fullsize_content_view(workspace_open);
        layout.set_titlebar_transparent(workspace_open);
        native_window(&layout).setTitleVisibility(if workspace_open {
            NSWindowTitleVisibility::Hidden
        } else {
            NSWindowTitleVisibility::Visible
        });
    });
    use_effect(move || {
        let hidden = workspace_open() && hidden();
        let native = native_window(&window);
        for control in [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ] {
            if let Some(button) = native.standardWindowButton(control) {
                button.setHidden(hidden);
            }
        }
    });
}

fn native_window(window: &Window) -> &NSWindow {
    // Tao owns this NSWindow, and Dioxus runs desktop hooks on the main thread.
    unsafe { &*window.ns_window().cast::<NSWindow>() }
}
