//! RuxtUI Showcase: a documentation-style tour of every component.

mod examples;
mod page;
mod showcase;
#[cfg(test)]
mod testing;
mod theme_options;
mod theme_panel;
#[cfg(target_family = "wasm")]
mod web;

use std::borrow::Cow;

use gpui::{
    App, Bounds, Result, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};

use showcase::Showcase;

fn init(cx: &mut App) -> Result<()> {
    ruxtui::init(cx)?;
    cx.text_system()
        .add_fonts(vec![Cow::Borrowed(include_bytes!(
            "../assets/GeistMono-Regular.ttf"
        ))])
}

/// Loads the fonts and opens the Showcase window.
pub fn open(cx: &mut App) -> Result<()> {
    init(cx)?;
    let bounds = Bounds::centered(None, size(px(1480.), px(920.)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(760.), px(520.))),
            titlebar: Some(TitlebarOptions {
                title: Some("RuxtUI Showcase".into()),
                ..Default::default()
            }),
            ..Default::default()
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
