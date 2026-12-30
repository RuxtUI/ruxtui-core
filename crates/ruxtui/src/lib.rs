//! RuxtUI: native interface components for [GPUI](https://gpui.rs).
//!
//! ```no_run
//! use gpui::{App, Context, IntoElement, ParentElement, Render, Window};
//! use ruxtui::{Button, ButtonVariant, app_root};
//!
//! struct Hello;
//!
//! impl Render for Hello {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         app_root(cx).child(
//!             Button::new("save", "Save")
//!                 .variant(ButtonVariant::Primary)
//!                 .on_click(|_, _, _| println!("saved")),
//!         )
//!     }
//! }
//!
//! // Once, when the application starts:
//! fn setup(cx: &mut App) {
//!     ruxtui::init(cx).expect("failed to initialize RuxtUI");
//! }
//! ```

#![warn(missing_docs)]

mod components;
mod theme;
pub mod tokens;

use std::borrow::Cow;

use gpui::{App, Div, KeyBinding, ParentElement as _, Result, Styled as _, Window, actions, div};

pub use components::*;
pub use theme::{ActiveTheme, Theme, ThemeColors, ThemeMode};
use tokens::{TextToken as _, text};

actions!(
    ruxtui,
    [
        /// Moves focus to the next control.
        FocusNext,
        /// Moves focus to the previous control.
        FocusPrevious
    ]
);

/// Sets up the library: registers the fonts, Tab navigation, the [`Input`] key
/// bindings and the theme, which starts light or dark to match the system.
///
/// Call it once, before opening the first window.
pub fn init(cx: &mut App) -> Result<()> {
    cx.text_system().add_fonts(vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-Regular.ttf")),
    ])?;
    bind_focus_keys(cx);
    components::bind_input_keys(cx);
    Theme::for_mode(cx.window_appearance().into()).apply(cx);
    Ok(())
}

/// Root element of a window: fills the space and applies the theme's background,
/// text color and typography, which components inherit. It also shows each [`Toast`].
pub fn app_root(cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .size_full()
        .bg(theme.colors.background)
        .text_color(theme.colors.foreground)
        .font_family(theme.font_family.clone())
        .text_token(text::BASE)
        .child(components::ToastHost)
}

/// GPUI tracks focus order but leaves Tab to the application. These actions are
/// global so they also work when nothing is focused yet.
fn bind_focus_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
    cx.on_action(|_: &FocusNext, cx| move_focus(cx, Window::focus_next));
    cx.on_action(|_: &FocusPrevious, cx| move_focus(cx, Window::focus_prev));
}

fn move_focus(cx: &mut App, step: fn(&mut Window, &mut App)) {
    // The window is borrowed while it dispatches the key, hence the `defer`.
    cx.defer(move |cx| {
        if let Some(window) = cx.active_window() {
            // Only fails if the window has just been closed.
            let _ = window.update(cx, |_, window, cx| {
                components::step_focus(step, window, cx);
                components::reveal_focus(window, cx);
            });
        }
    });
}
