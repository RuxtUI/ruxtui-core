use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::*, px,
};

use super::{Icon, IconName, Shimmer};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text},
};

/// Appearance of a [`Marker`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkerVariant {
    /// Text alone, for something that happened between two messages.
    #[default]
    Default,
    /// Text in the middle of a line, for a change of day or of subject.
    Separator,
    /// Text over a line, for the start of a part.
    Border,
}

/// Quiet note between the messages of a conversation or the entries of a history.
///
/// ```
/// # use ruxtui::{IconName, Marker, MarkerVariant};
/// Marker::new("Today").variant(MarkerVariant::Separator);
/// Marker::new("Read 3 files").icon(IconName::FileText);
/// ```
#[derive(IntoElement)]
pub struct Marker {
    text: SharedString,
    icon: Option<IconName>,
    variant: MarkerVariant,
    loading: Option<ElementId>,
}

impl Marker {
    /// Creates a marker.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            icon: None,
            variant: MarkerVariant::default(),
            loading: None,
        }
    }

    /// Shows an icon before the text.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the appearance.
    pub fn variant(mut self, variant: MarkerVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Shows the text as a [`Shimmer`] while something goes on, and announces it. The
    /// `id` must be unique in the window.
    pub fn loading(mut self, id: impl Into<ElementId>) -> Self {
        self.loading = Some(id.into());
        self
    }
}

impl RenderOnce for Marker {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let line = || div().flex_1().h(px(1.)).bg(colors.border);
        let is_separator = self.variant == MarkerVariant::Separator;
        let text = match self.loading {
            Some(id) => Shimmer::new(id, self.text).into_any_element(),
            None => self.text.into_any_element(),
        };
        div()
            .flex()
            .items_center()
            .gap(space::SM)
            .w_full()
            .text_token(text::BASE)
            .text_color(colors.muted_foreground)
            .when(self.variant == MarkerVariant::Border, |this| {
                this.pb(space::SM).border_b_1().border_color(colors.border)
            })
            .when(is_separator, |this| this.child(line().mr(space::XS)))
            .children(self.icon.map(Icon::new))
            .child(div().min_w_0().child(text))
            .when(is_separator, |this| this.child(line().ml(space::XS)))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{draw, measure};

    #[gpui::test]
    fn every_variant_fills_the_width(cx: &mut TestAppContext) {
        for (variant, height) in [
            (MarkerVariant::Default, 20.),
            (MarkerVariant::Separator, 20.),
            (MarkerVariant::Border, 29.),
        ] {
            for loading in [false, true] {
                let cx = draw(cx, move || {
                    let marker = Marker::new("Today").icon(IconName::Clock).variant(variant);
                    div().w(px(300.)).child(if loading {
                        marker.loading("marker")
                    } else {
                        marker
                    })
                });
                assert_eq!(measure(cx), (300., height), "{variant:?}");
            }
        }
    }
}
