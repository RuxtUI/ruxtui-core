use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{IconName, Marker, MarkerVariant};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .max_w(px(440.))
            .children([
                Marker::new("Changes in the project").variant(MarkerVariant::Border),
                Marker::new("Read 3 files").icon(IconName::FileText),
                Marker::new("Changed 2 files").icon(IconName::Pencil),
                Marker::new("Today").variant(MarkerVariant::Separator),
                Marker::new("Building the project...")
                    .icon(IconName::Hammer)
                    .loading("build"),
            ])
    }
}
