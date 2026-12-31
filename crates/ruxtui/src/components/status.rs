use gpui::{
    App, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::*, px, rems,
};

use crate::{
    ActiveTheme, ThemeColors,
    tokens::{TextToken as _, space, text},
};

/// What the dot of a [`Status`] says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusVariant {
    /// Nothing going on: offline, paused, draft.
    #[default]
    Neutral,
    /// Available or working: online, connected.
    Success,
    /// Needs some care: away, slow.
    Warning,
    /// Not available or failed: busy, disconnected.
    Destructive,
}

impl StatusVariant {
    fn color(self, colors: &ThemeColors) -> Hsla {
        match self {
            Self::Neutral => colors.muted_foreground,
            Self::Success => colors.success,
            Self::Warning => colors.warning,
            Self::Destructive => colors.destructive,
        }
    }
}

/// State of a person, a device or a service: a colored dot and its name.
///
/// The name is always visible, because color alone does not reach everyone. For a label
/// that stands out more, use [`Badge`](super::Badge).
///
/// ```
/// # use ruxtui::{Status, StatusVariant};
/// Status::new("Online").variant(StatusVariant::Success);
/// ```
#[derive(IntoElement)]
pub struct Status {
    label: SharedString,
    variant: StatusVariant,
}

impl Status {
    /// Creates a neutral status.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            variant: StatusVariant::default(),
        }
    }

    /// Sets the color of the dot.
    pub fn variant(mut self, variant: StatusVariant) -> Self {
        self.variant = variant;
        self
    }
}

impl RenderOnce for Status {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(space::SM)
            .text_token(text::BASE)
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "ruxtui-status-dot".into())
                    .size(rems(0.5))
                    .rounded(px(999.))
                    .bg(self.variant.color(&cx.theme().colors)),
            )
            .child(div().min_w_0().truncate().child(self.label))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::{
        Theme,
        components::testing::{draw, measure, size_of},
    };

    #[gpui::test]
    fn the_dot_keeps_its_size_beside_a_long_name(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div()
                .flex()
                .flex_col()
                .w(px(80.))
                .child(Status::new("Waiting for the other computer to answer"))
        });
        assert_eq!(size_of(cx, "ruxtui-status-dot"), (8., 8.));
        assert_eq!(measure(cx), (80., 20.));
    }

    #[test]
    fn each_variant_has_its_own_color() {
        for theme in [Theme::light(), Theme::dark()] {
            let colors = [
                StatusVariant::Neutral,
                StatusVariant::Success,
                StatusVariant::Warning,
                StatusVariant::Destructive,
            ]
            .map(|variant| variant.color(&theme.colors));
            for (index, color) in colors.iter().enumerate() {
                assert!(!colors[..index].contains(color), "{:?}", theme.mode);
            }
        }
    }
}
