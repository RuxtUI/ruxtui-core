use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{IconName, Toggle, ToggleVariant};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().items_center().gap_2().children([
            Toggle::icon_only("default", "Italic", IconName::Italic),
            Toggle::icon_only("pressed", "Italic", IconName::Italic).pressed(true),
            Toggle::icon_only("outline", "Italic", IconName::Italic)
                .variant(ToggleVariant::Outline),
            Toggle::icon_only("disabled", "Italic", IconName::Italic).disabled(true),
        ])
    }
}
