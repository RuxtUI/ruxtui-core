use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, StyleRefinement, Styled,
    Window, div, prelude::*, px, rems,
};

use super::selection;
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

/// Surface that groups related content.
///
/// Compose it with [`CardHeader`], [`CardContent`] and [`CardFooter`]; every part
/// is optional. [`Styled`] methods adjust the card, for example `.w(px(360.))`.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::*;
/// Card::new()
///     .child(CardHeader::new().child(CardTitle::new("Project")))
///     .child(CardContent::new().child("Content"));
/// ```
#[derive(IntoElement, Default)]
pub struct Card {
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Card {
    /// Creates an empty card.
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let mut card = div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .py(space::LG)
            .rounded(theme.radius_xl())
            .border_1()
            .border_color(theme.colors.border)
            .bg(theme.colors.card)
            .text_color(theme.colors.card_foreground)
            .text_token(text::BASE);
        card.style().refine(&self.style);
        card.children(self.children)
    }
}

/// Top of the card: usually [`CardTitle`] and [`CardDescription`].
#[derive(IntoElement, Default)]
pub struct CardHeader {
    children: Vec<AnyElement>,
    action: Option<AnyElement>,
}

impl CardHeader {
    /// Creates an empty header.
    pub fn new() -> Self {
        Self::default()
    }

    /// Places an element at the top right corner.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl ParentElement for CardHeader {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardHeader {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_start()
            .gap(space::SM)
            .px(space::LG)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(space::XS)
                    .children(self.children),
            )
            .children(self.action)
    }
}

/// Card title.
#[derive(IntoElement)]
pub struct CardTitle {
    text: SharedString,
}

impl CardTitle {
    /// Creates a title.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for CardTitle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .text_token(text::LG)
            .font_weight(weight::MEDIUM)
            .child(selection::text(self.text))
    }
}

/// Supporting text below the title.
#[derive(IntoElement)]
pub struct CardDescription {
    text: SharedString,
}

impl CardDescription {
    /// Creates a description.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl RenderOnce for CardDescription {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .text_token(text::BASE)
            .text_color(cx.theme().colors.muted_foreground)
            .child(selection::text(self.text))
    }
}

/// Card body.
#[derive(IntoElement, Default)]
pub struct CardContent {
    children: Vec<AnyElement>,
}

impl CardContent {
    /// Creates an empty body.
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for CardContent {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardContent {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .px(space::LG)
            .children(self.children)
    }
}

/// Card footer, with the actions in a row.
#[derive(IntoElement, Default)]
pub struct CardFooter {
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl CardFooter {
    /// Creates an empty footer.
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for CardFooter {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for CardFooter {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CardFooter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let mut footer = div()
            .flex()
            .items_center()
            .gap(space::SM)
            .p(space::LG)
            // Cancels the card's bottom padding so the fill reaches its edge.
            .mb(rems(-space::LG.0))
            .rounded_b(theme.radius_xl() - px(1.))
            .border_t_1()
            .border_color(theme.colors.border)
            .bg(theme.colors.muted.opacity(0.5));
        footer.style().refine(&self.style);
        footer.children(self.children)
    }
}
