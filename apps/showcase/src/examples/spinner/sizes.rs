use gpui::{Context, IntoElement, Render, Window, div, prelude::*, rems};
use ruxtui::{ActiveTheme, Spinner};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().colors.muted_foreground;
        div().flex().items_center().gap_6().children([
            Spinner::new("small", "Loading projects"),
            Spinner::new("medium", "Loading projects").size(rems(1.5)),
            Spinner::new("large", "Loading projects")
                .size(rems(2.))
                .color(muted),
        ])
    }
}
