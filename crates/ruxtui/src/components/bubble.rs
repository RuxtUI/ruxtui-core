use gpui::{
    AnyElement, App, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    div, prelude::*, px, relative, rems, transparent_black,
};

use super::selection;
use crate::{
    ActiveTheme, Theme,
    tokens::{TextToken as _, space, text},
};

/// How far the reactions hang below the bubble, in rem.
const HANG: f32 = 1.125;

/// Appearance of a [`Bubble`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BubbleVariant {
    /// The strongest, for what the user of the app wrote.
    #[default]
    Default,
    /// Gray, for what the others wrote.
    Secondary,
    /// With a soft tone of the primary color.
    Tinted,
    /// With an outline.
    Outline,
    /// Without a bubble, for long answers. It takes the whole width.
    Ghost,
    /// For a message that failed.
    Destructive,
}

impl BubbleVariant {
    /// Fill, text and border.
    fn colors(self, theme: &Theme) -> (Hsla, Hsla, Hsla) {
        let colors = &theme.colors;
        let none = transparent_black();
        match self {
            Self::Default => (colors.primary, colors.primary_foreground, none),
            Self::Secondary => (colors.secondary, colors.secondary_foreground, none),
            Self::Tinted => (theme.tint(colors.primary), colors.foreground, none),
            Self::Outline => (colors.background, colors.foreground, colors.border),
            Self::Ghost => (none, colors.foreground, none),
            Self::Destructive => (theme.tint(colors.destructive), colors.destructive, none),
        }
    }
}

/// Balloon with one part of a conversation.
///
/// It is as wide as its content, up to 80% of the container. Put it in a
/// [`Message`](super::Message), which places it on the side of who wrote it and announces
/// its text. Children go under the text.
///
/// ```
/// # use ruxtui::{Bubble, BubbleVariant};
/// Bubble::new("See you tomorrow").variant(BubbleVariant::Secondary);
/// ```
#[derive(IntoElement)]
pub struct Bubble {
    pub(super) text: SharedString,
    pub(super) variant: BubbleVariant,
    children: Vec<AnyElement>,
    reactions: Option<AnyElement>,
}

impl Bubble {
    /// Creates a bubble. With an empty `text`, it only shows its children.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            variant: BubbleVariant::default(),
            children: Vec::new(),
            reactions: None,
        }
    }

    /// Sets the appearance.
    pub fn variant(mut self, variant: BubbleVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Shows reactions over the bottom edge.
    pub fn reactions(mut self, reactions: impl IntoElement) -> Self {
        self.reactions = Some(reactions.into_any_element());
        self
    }
}

impl ParentElement for Bubble {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Bubble {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (fill, foreground, border) = self.variant.colors(theme);
        let is_ghost = self.variant == BubbleVariant::Ghost;
        let reactions = self.reactions.map(|reactions| {
            div()
                .absolute()
                .bottom(rems(-HANG))
                .right(space::MD)
                .debug_selector(|| "ruxtui-bubble-reactions".into())
                .flex()
                .items_center()
                .gap(space::XS)
                .px(px(6.))
                .py(px(2.))
                .rounded(px(999.))
                // Cuts the pill out of the bubble.
                .border_3()
                .border_color(theme.colors.background)
                .bg(theme.colors.muted)
                .text_color(theme.colors.foreground)
                .child(reactions)
        });

        div()
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .max_w(relative(if is_ghost { 1. } else { 0.8 }))
            .when(is_ghost, |this| this.w_full())
            .when(reactions.is_some(), |this| this.mb(rems(HANG)))
            .child(
                div()
                    .debug_selector(|| "ruxtui-bubble".into())
                    .flex()
                    .flex_col()
                    .gap(space::SM)
                    .min_w_0()
                    .when(!is_ghost, |this| {
                        this.px(space::MD)
                            .py(space::SM)
                            .border_1()
                            .border_color(border)
                            .rounded(theme.radius_xl())
                            .bg(fill)
                    })
                    .text_color(foreground)
                    .text_token(text::BASE)
                    .line_height(rems(1.4375))
                    .when(!self.text.is_empty(), |this| {
                        this.child(div().min_w_0().child(selection::text(self.text)))
                    })
                    .children(self.children),
            )
            .children(reactions)
    }
}
