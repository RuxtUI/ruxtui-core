use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled,
    Window, div, prelude::*, rems,
};

use super::{Icon, IconName, selection};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Appearance of an [`Alert`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertVariant {
    /// Neutral information.
    #[default]
    Default,
    /// Something worth knowing.
    Info,
    /// Something worked.
    Success,
    /// Something that may need care.
    Warning,
    /// Something went wrong.
    Destructive,
}

/// Message that stays on the page until its cause is gone.
///
/// Screen readers announce it when it appears. Children go under the description,
/// for example a button that solves the problem.
///
/// ```
/// # use ruxtui::{Alert, AlertVariant, IconName};
/// Alert::new("payment", "Payment failed")
///     .description("Check the card number and try again.")
///     .icon(IconName::CircleExclamationPoint)
///     .variant(AlertVariant::Destructive);
/// ```
#[derive(IntoElement)]
pub struct Alert {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<IconName>,
    variant: AlertVariant,
    children: Vec<AnyElement>,
}

impl Alert {
    /// Creates an alert. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            icon: None,
            variant: AlertVariant::default(),
            children: Vec::new(),
        }
    }

    /// Adds text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Shows an icon beside the text.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the appearance.
    pub fn variant(mut self, variant: AlertVariant) -> Self {
        self.variant = variant;
        self
    }
}

impl ParentElement for Alert {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Alert {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let (title, description) = match self.variant {
            AlertVariant::Default => (colors.card_foreground, colors.muted_foreground),
            AlertVariant::Info => (colors.info, colors.info),
            AlertVariant::Success => (colors.success, colors.success),
            AlertVariant::Warning => (colors.warning, colors.warning),
            AlertVariant::Destructive => (colors.destructive, colors.destructive),
        };

        div()
            .id(self.id)
            .role(Role::Alert)
            .aria_label(self.title.clone())
            .when_some(self.description.clone(), |this, text| {
                this.aria_description(text)
            })
            .flex()
            .items_start()
            .gap(space::SM)
            .w_full()
            .px(ControlSize::PADDING)
            .py(space::SM)
            .rounded(theme.radius)
            .border_1()
            .border_color(colors.border)
            .bg(colors.card)
            .text_color(title)
            .text_token(text::BASE)
            .children(
                self.icon
                    .map(|icon| div().flex_none().mt(rems(0.125)).child(Icon::new(icon))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(rems(0.125))
                    .child(
                        div()
                            .font_weight(weight::MEDIUM)
                            .child(selection::text(self.title)),
                    )
                    .children(
                        self.description
                            .map(|text| div().text_color(description).child(selection::text(text))),
                    )
                    .when(!self.children.is_empty(), |this| {
                        this.child(
                            div()
                                .flex()
                                .gap(space::SM)
                                .mt(space::SM)
                                .children(self.children),
                        )
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{draw, measure};

    const PADDING_AND_BORDER: f32 = 18.;

    #[gpui::test]
    fn grows_with_its_content(cx: &mut TestAppContext) {
        let height = |cx: &mut TestAppContext, build: fn() -> Alert| {
            measure(draw(cx, move || div().w(px(400.)).child(build()))).1
        };
        assert_eq!(
            height(cx, || Alert::new("alert", "Saved")),
            20. + PADDING_AND_BORDER
        );
        assert_eq!(
            height(cx, || Alert::new("alert", "Failed")
                .icon(IconName::CircleExclamationPoint)
                .variant(AlertVariant::Destructive)
                .description("Try again.")),
            42. + PADDING_AND_BORDER
        );
        assert_eq!(
            height(cx, || Alert::new("alert", "Failed")
                .child(div().size(px(28.)))),
            20. + 2. + 8. + 28. + PADDING_AND_BORDER
        );
    }
}
