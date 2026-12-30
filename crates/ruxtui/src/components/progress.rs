use gpui::{
    App, ElementId, IntoElement, RenderOnce, Role, SharedString, StyleRefinement, Styled, Window,
    div, prelude::*, px, relative,
};

use crate::{ActiveTheme, tokens::space};

const FULL: f32 = 100.;

/// Bar that shows how much of a task is done.
///
/// It fills the width of its container. For work of unknown length, use
/// [`Spinner`](super::Spinner).
///
/// ```
/// # use ruxtui::Progress;
/// Progress::new("upload", "Uploading files").value(40.);
/// ```
#[derive(IntoElement)]
pub struct Progress {
    id: ElementId,
    label: SharedString,
    value: f32,
    style: StyleRefinement,
}

impl Progress {
    /// Creates an empty bar. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: 0.,
            style: StyleRefinement::default(),
        }
    }

    /// Sets how much is done, from 0 to 100. Values outside the range are clamped.
    pub fn value(mut self, percent: f32) -> Self {
        // 0 / 0 is NaN, which `clamp` would let through.
        self.value = if percent.is_nan() {
            0.
        } else {
            percent.clamp(0., FULL)
        };
        self
    }
}

impl Styled for Progress {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Progress {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let mut track = div()
            .id(self.id)
            .role(Role::ProgressIndicator)
            .aria_label(self.label)
            .aria_numeric_value(self.value.into())
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(FULL.into())
            .h(space::XS)
            .w_full()
            .rounded(px(999.))
            .overflow_hidden()
            .bg(colors.muted);
        track.style().refine(&self.style);
        track.child(
            div()
                .debug_selector(|| "ruxtui-progress-fill".into())
                .h_full()
                .w(relative(self.value / FULL))
                .rounded(px(999.))
                .bg(colors.primary),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{draw, measure, size_of};

    #[gpui::test]
    fn fills_in_proportion_to_the_value(cx: &mut TestAppContext) {
        for (value, width) in [
            (0., 0.),
            (40., 80.),
            (100., 200.),
            (-5., 0.),
            (180., 200.),
            (f32::NAN, 0.),
        ] {
            let cx = draw(cx, move || {
                Progress::new("bar", "Upload").value(value).w(px(200.))
            });
            assert_eq!(measure(cx), (200., 4.));
            assert_eq!(size_of(cx, "ruxtui-progress-fill").0, width, "{value}");
        }
    }
}
