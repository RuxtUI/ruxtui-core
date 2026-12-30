use gpui::{
    App, Axis, IntoElement, RenderOnce, StyleRefinement, Styled, Window, div, prelude::*, px,
};

use crate::ActiveTheme;

/// Thin line between groups of content.
///
/// It is decorative, so screen readers skip it. [`Styled`] methods adjust it, for
/// example `.my_4()`.
///
/// ```
/// # use ruxtui::Separator;
/// Separator::horizontal();
/// ```
#[derive(IntoElement)]
pub struct Separator {
    axis: Axis,
    style: StyleRefinement,
}

impl Separator {
    /// Line that fills the width of its container.
    pub fn horizontal() -> Self {
        Self::new(Axis::Horizontal)
    }

    /// Line that fills the height of the row it is in.
    pub fn vertical() -> Self {
        Self::new(Axis::Vertical)
    }

    fn new(axis: Axis) -> Self {
        Self {
            axis,
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for Separator {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Separator {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut line = div()
            .flex_none()
            .bg(cx.theme().colors.border)
            .map(|this| match self.axis {
                Axis::Horizontal => this.h(px(1.)).w_full(),
                Axis::Vertical => this.w(px(1.)).self_stretch(),
            });
        line.style().refine(&self.style);
        line
    }
}
