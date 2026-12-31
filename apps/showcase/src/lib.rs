//! RuxtUI Showcase: a documentation-style tour of every component.

mod examples;
mod page;
mod showcase;
mod skill;
#[cfg(test)]
mod testing;
mod theme_options;
mod theme_panel;
#[cfg(target_family = "wasm")]
mod web;

use gpui::{App, Bounds, Result, WindowBounds, WindowOptions, prelude::*, px, size};
use ruxtui::TitleBar;

use showcase::Showcase;

const APP_ID: &str = "com.ruxtui.Showcase";
const NAME: &str = "RuxtUI Showcase";

/// Sets up the library and opens the Showcase window.
pub fn open(cx: &mut App) -> Result<()> {
    ruxtui::init(cx)?;
    cx.set_app_identity(APP_ID, NAME);
    let bounds = Bounds::centered(None, size(px(1480.), px(920.)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(760.), px(520.))),
            app_id: Some(APP_ID.into()),
            ..TitleBar::window_options(NAME)
        },
        |_, cx| cx.new(Showcase::new),
    )
    .detach_and_log_err(cx);
    cx.activate(true);
    Ok(())
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    #[gpui::test]
    fn opens_one_window(cx: &mut TestAppContext) {
        cx.update(|cx| super::open(cx).unwrap());
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1);
    }
}
