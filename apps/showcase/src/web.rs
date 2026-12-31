use std::cell::RefCell;

use gpui::{
    AnyView, App, ApplicationHandle, Context, IntoElement, ParentElement, Render, Window,
    WindowOptions, div, prelude::*,
};
use ruxtui::{Theme, ThemeMode, app_root, tokens::space};
use wasm_bindgen::prelude::*;

use crate::{examples, page::centered};

thread_local! {
    static APPLICATION: RefCell<Option<ApplicationHandle>> = const { RefCell::new(None) };
}

struct Preview {
    view: AnyView,
    /// A complete application, which fills the window.
    is_screen: bool,
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.is_screen {
            return app_root(cx).child(self.view.clone());
        }
        app_root(cx).child(
            div()
                .id("preview")
                .size_full()
                .overflow_y_scroll()
                .child(centered(self.view.clone()).min_h_full().p(space::XL)),
        )
    }
}

fn theme(dark: bool) -> Theme {
    Theme::for_mode(if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    })
}

/// Starts the module in the page that loaded it: one example when `example` is an
/// id such as `button/sizes`, or the whole Showcase.
#[wasm_bindgen]
pub fn run(example: Option<String>, dark: bool) {
    gpui_platform::web_init();
    let handle = gpui_platform::single_threaded_web().run_embedded(move |cx| {
        start(example, dark, cx).expect("failed to start the preview");
    });
    APPLICATION.with(|application| *application.borrow_mut() = Some(handle));
}

fn start(example: Option<String>, dark: bool, cx: &mut App) -> gpui::Result<()> {
    let Some(id) = example else {
        crate::open(cx)?;
        theme(dark).apply(cx);
        return Ok(());
    };
    ruxtui::init(cx)?;
    theme(dark).apply(cx);
    let view = examples::build(&id, cx).unwrap_or_else(|| panic!("unknown example: {id}"));
    let is_screen = id.starts_with("screens/");
    cx.open_window(WindowOptions::default(), move |_, cx| {
        cx.new(|_| Preview { view, is_screen })
    })
    .detach_and_log_err(cx);
    Ok(())
}

/// Switches a running module between the light and dark themes.
#[wasm_bindgen]
pub fn set_dark(dark: bool) {
    APPLICATION.with(|application| {
        if let Some(application) = &*application.borrow() {
            application.update(|cx| theme(dark).apply(cx));
        }
    });
}
