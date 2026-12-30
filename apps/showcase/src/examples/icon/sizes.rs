use gpui::{Context, IntoElement, Render, Window, div, prelude::*, rems};
use ruxtui::{ActiveTheme, Icon, IconName};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &cx.theme().colors;
        div().flex().items_center().gap_4().children([
            Icon::new(IconName::Rocket),
            Icon::new(IconName::Rocket).size(rems(1.5)),
            Icon::new(IconName::Rocket)
                .size(rems(2.))
                .color(colors.muted_foreground),
            Icon::new(IconName::Rocket)
                .size(rems(2.5))
                .color(colors.destructive),
        ])
    }
}
