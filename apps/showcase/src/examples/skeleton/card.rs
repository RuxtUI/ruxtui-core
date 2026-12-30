use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px, relative};
use ruxtui::Skeleton;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_4()
            .w_full()
            .max_w(px(320.))
            .child(Skeleton::new("photo").size_10().rounded_full())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap_2()
                    .child(Skeleton::new("name").h_4().w_full())
                    .child(Skeleton::new("role").h_4().w(relative(0.7))),
            )
    }
}
