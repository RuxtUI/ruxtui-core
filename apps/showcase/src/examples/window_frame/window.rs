use gpui::{Bounds, Context, IntoElement, Render, Window, WindowBounds, WindowOptions, div};
use gpui::{prelude::*, px, size};
use ruxtui::{Button, ButtonVariant, Icon, IconName, TitleBar, WindowFrame, app_root};

struct Document;

impl Render for Document {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        WindowFrame::new(
            app_root(cx)
                .flex()
                .flex_col()
                .child(
                    TitleBar::new("title-bar")
                        .icon(Icon::new(IconName::FileText))
                        .title("Untitled"),
                )
                .child(div().p_6().child("Drag the bar to move the window.")),
        )
    }
}

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // A page of the browser cannot open another window.
        let browser = cfg!(target_family = "wasm");
        Button::new("open", "Open window")
            .variant(ButtonVariant::Outline)
            .disabled(browser)
            .on_click(|_, _, cx| {
                let bounds = Bounds::centered(None, size(px(560.), px(360.)), cx);
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..TitleBar::window_options("Untitled")
                };
                cx.open_window(options, |_, cx| cx.new(|_| Document))
                    .detach_and_log_err(cx);
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opens_a_window(cx: &mut TestAppContext) {
        let (_, visual) = open(cx, |_| Example);
        activate(visual, 1);
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 2);
    }
}
