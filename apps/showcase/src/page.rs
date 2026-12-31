use std::sync::Arc;

use gpui::{
    AnyView, App, Context, FontFeatures, IntoElement, ParentElement, Render, Styled, Window, div,
    prelude::*, px,
};
use ruxtui::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

use crate::examples::{Component, Example};

/// Documentation page of a component: every example with its source.
pub struct Page {
    component: &'static Component,
    demos: Vec<AnyView>,
}

impl Page {
    pub fn new(component: &'static Component, cx: &mut App) -> Self {
        let demos = component
            .examples
            .iter()
            .map(|example| (example.build)(cx))
            .collect();
        Self { component, demos }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let examples = self.component.examples.iter().zip(&self.demos);
        div()
            .flex()
            .flex_col()
            .gap(space::XXL)
            .w_full()
            .max_w(px(720.))
            .mx_auto()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::SM)
                    .child(
                        div()
                            .text_token(text::DISPLAY)
                            .font_weight(weight::SEMIBOLD)
                            .child(self.component.title),
                    )
                    .child(
                        div()
                            .text_token(text::LG)
                            .text_color(cx.theme().colors.muted_foreground)
                            .child(self.component.intro),
                    ),
            )
            .children(examples.map(|(example, demo)| section(example, demo.clone(), cx)))
    }
}

/// A complete application, in a frame with the size of a window.
pub struct ScreenPage(pub AnyView);

impl Render for ScreenPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .h(px(760.))
            .rounded(theme.radius_xl())
            .border_1()
            .border_color(theme.colors.border)
            .overflow_hidden()
            .child(self.0.clone())
    }
}

/// Geist Mono keeps its ligatures under `liga`, which GPUI's
/// `FontFeatures::disable_ligatures` leaves on.
fn no_ligatures() -> FontFeatures {
    FontFeatures(Arc::new(vec![("calt".into(), 0), ("liga".into(), 0)]))
}

fn section(example: &Example, demo: AnyView, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let radius = theme.radius_xl();

    div()
        .flex()
        .flex_col()
        .gap(space::LG)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::XS)
                .child(
                    div()
                        .text_token(text::LG)
                        .font_weight(weight::MEDIUM)
                        .child(example.title),
                )
                .child(
                    div()
                        .text_color(colors.muted_foreground)
                        .child(example.note),
                ),
        )
        .child(
            div()
                .rounded(radius)
                .border_1()
                .border_color(colors.border)
                .child(centered(demo).min_h(px(220.)).p(space::XXL))
                .child(
                    div()
                        .id(example.id)
                        .max_h(px(320.))
                        .overflow_scroll()
                        .p(space::LG)
                        .border_t_1()
                        .border_color(colors.border)
                        .rounded_b(radius - px(1.))
                        .bg(colors.muted.opacity(0.5))
                        .font_family(theme.mono_font_family.clone())
                        .font_features(no_ligatures())
                        .text_token(text::SM)
                        .whitespace_nowrap()
                        .child(example.source()),
                ),
        )
}

/// Centers a demo while letting it use the full width.
pub fn centered(demo: AnyView) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .child(div().flex().justify_center().w_full().child(demo))
}
