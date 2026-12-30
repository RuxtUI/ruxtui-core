use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Button, ScrollArea, ScrollAxes, tokens::space};

const REGIONS: [&str; 8] = [
    "North America",
    "South America",
    "Europe",
    "Africa",
    "Middle East",
    "South Asia",
    "East Asia",
    "Oceania",
];

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        ScrollArea::new("regions", "Regions")
            .axes(ScrollAxes::Horizontal)
            .w(px(320.))
            .border_1()
            .border_color(theme.colors.border)
            .rounded(theme.radius)
            .child(
                div()
                    .flex()
                    .gap(space::SM)
                    .p(space::LG)
                    .children(REGIONS.map(|region| Button::new(region, region))),
            )
    }
}
