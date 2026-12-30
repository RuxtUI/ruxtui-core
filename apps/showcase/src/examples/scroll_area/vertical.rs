use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, ScrollArea, Separator, tokens::space};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let versions = (1..=40).rev().map(|minor| {
            div()
                .child(div().py(space::SM).child(format!("Version 1.{minor}")))
                .child(Separator::horizontal())
        });
        ScrollArea::new("versions", "Versions")
            .w(px(192.))
            .h(px(240.))
            .border_1()
            .border_color(theme.colors.border)
            .rounded(theme.radius)
            .child(div().px(space::LG).py(space::SM).children(versions))
    }
}
