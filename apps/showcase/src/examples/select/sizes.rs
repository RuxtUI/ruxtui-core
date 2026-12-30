use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Select, tokens::ControlSize};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let select = |id, label| {
            Select::new(id, label)
                .placeholder(label)
                .options(["Viewer", "Editor", "Owner"])
        };

        div().flex().flex_col().gap_3().w(px(200.)).children([
            select("small", "Small").size(ControlSize::Sm),
            select("medium", "Medium"),
            select("large", "Large").size(ControlSize::Lg),
        ])
    }
}
