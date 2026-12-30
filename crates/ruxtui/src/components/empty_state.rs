use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, StyleRefinement, Styled,
    Window, div, prelude::*, rems,
};

use super::{Icon, IconName};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

const MAX_TEXT_WIDTH: f32 = 24.;

/// What a list or a page shows when it has no content yet.
///
/// Say why it is empty and add the next step as a child. [`Styled`] methods adjust
/// it, for example `.border_1().border_dashed()`.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Button, EmptyState, IconName};
/// EmptyState::new("No projects yet")
///     .description("Create the first one to get started.")
///     .icon(IconName::Folder)
///     .child(Button::new("create", "Create project"));
/// ```
#[derive(IntoElement)]
pub struct EmptyState {
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<IconName>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl EmptyState {
    /// Creates an empty state.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            icon: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Adds text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Shows an icon above the title.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl ParentElement for EmptyState {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for EmptyState {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let mut empty = div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::LG)
            .w_full()
            .p(space::XL)
            .rounded(theme.radius_xl())
            .border_color(colors.border)
            .text_color(colors.foreground)
            .text_token(text::BASE)
            .text_center();
        empty.style().refine(&self.style);

        empty
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(space::SM)
                    .max_w(rems(MAX_TEXT_WIDTH))
                    .children(self.icon.map(|icon| {
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(rems(2.))
                            .mb(space::SM)
                            .rounded(theme.radius)
                            .bg(colors.muted)
                            .child(Icon::new(icon))
                    }))
                    .child(div().font_weight(weight::MEDIUM).child(self.title))
                    .children(
                        self.description
                            .map(|text| div().text_color(colors.muted_foreground).child(text)),
                    ),
            )
            .when(!self.children.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(space::SM)
                        .children(self.children),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{draw, measure};

    #[gpui::test]
    fn grows_with_its_content(cx: &mut TestAppContext) {
        let height = |cx: &mut TestAppContext, build: fn() -> EmptyState| {
            measure(draw(cx, move || build().w(px(400.))))
        };
        let (padding, title, gap) = (48., 20., 8.);
        assert_eq!(
            height(cx, || EmptyState::new("Nothing")),
            (400., padding + title)
        );
        assert_eq!(
            height(cx, || EmptyState::new("Nothing")
                .description("Yet.")
                .icon(IconName::Folder)
                .child(div().size(px(32.))))
            .1,
            padding + (32. + gap) + gap + title + gap + 20. + 16. + 32.
        );
    }
}
