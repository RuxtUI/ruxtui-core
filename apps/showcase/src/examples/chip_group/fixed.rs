use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::ChipGroup;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(ChipGroup::new("topics", "Topics").chips(["Rust", "GPUI", "Desktop"]))
            .child(
                ChipGroup::new("members", "Members")
                    .chips(["Ana Souza", "Leo Martins"])
                    .disabled(true)
                    .on_remove(|_, _, _| {}),
            )
    }
}
