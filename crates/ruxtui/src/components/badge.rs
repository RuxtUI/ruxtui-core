use gpui::{
    App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px, rems,
    transparent_black,
};

use super::{Icon, IconName};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

/// Appearance of a [`Badge`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeVariant {
    /// Strongest emphasis.
    #[default]
    Primary,
    /// Neutral information.
    Secondary,
    /// Outline only, for secondary data.
    Outline,
    /// Something worth knowing.
    Info,
    /// Something that worked or is available.
    Success,
    /// Something that may need care.
    Warning,
    /// Error.
    Destructive,
}

/// Short status or category label. Not interactive.
///
/// ```
/// # use ruxtui::{Badge, BadgeVariant};
/// Badge::new("Beta").variant(BadgeVariant::Secondary);
/// ```
#[derive(IntoElement)]
pub struct Badge {
    pub(super) label: SharedString,
    icon: Option<IconName>,
    variant: BadgeVariant,
}

impl Badge {
    /// Creates a primary badge.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            variant: BadgeVariant::default(),
        }
    }

    /// Shows an icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the appearance.
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let none = transparent_black();
        let (fill, foreground, border) = match self.variant {
            BadgeVariant::Primary => (colors.primary, colors.primary_foreground, none),
            BadgeVariant::Secondary => (colors.secondary, colors.secondary_foreground, none),
            BadgeVariant::Outline => (none, colors.foreground, colors.border),
            BadgeVariant::Info => (theme.tint(colors.info), colors.info, none),
            BadgeVariant::Success => (theme.tint(colors.success), colors.success, none),
            BadgeVariant::Warning => (theme.tint(colors.warning), colors.warning, none),
            BadgeVariant::Destructive => (theme.destructive_tint(), colors.destructive, none),
        };

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(space::XS)
            .h(rems(1.25))
            .px(if self.icon.is_some() {
                rems(0.375)
            } else {
                space::SM
            })
            .rounded(px(999.))
            .border_1()
            .border_color(border)
            .bg(fill)
            .text_color(foreground)
            .text_token(text::XS)
            .font_weight(weight::MEDIUM)
            .whitespace_nowrap()
            .children(self.icon.map(|icon| Icon::new(icon).size(rems(0.75))))
            .child(self.label)
    }
}
