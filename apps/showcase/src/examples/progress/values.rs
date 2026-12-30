use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::Progress;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_6()
            .w_full()
            .max_w(px(360.))
            .children([
                Progress::new("started", "Download").value(12.),
                Progress::new("halfway", "Upload").value(56.),
                Progress::new("done", "Backup").value(100.),
            ])
    }
}
