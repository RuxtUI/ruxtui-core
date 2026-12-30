use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, App, ElementId, IntoElement, RenderOnce, StyleRefinement, Styled,
    Window, div, prelude::*,
};

use crate::ActiveTheme;

const PULSE: Duration = Duration::from_secs(2);
const FRAMES_PER_SECOND: f32 = 30.;

/// Placeholder with the shape of content that is still loading.
///
/// It has no size of its own: set one with the [`Styled`] methods. Screen readers
/// skip it, so also say that something is loading, for example with a
/// [`Spinner`](super::Spinner).
///
/// ```
/// # use gpui::Styled;
/// # use ruxtui::Skeleton;
/// Skeleton::new("title").h_4().w_48();
/// Skeleton::new("photo").size_10().rounded_full();
/// ```
#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    style: StyleRefinement,
}

impl Skeleton {
    /// Creates a placeholder. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for Skeleton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Fades to half and back over one cycle, starting at full opacity.
fn pulse(time: f32) -> f32 {
    0.75 + 0.25 * (time * std::f32::consts::TAU).cos()
}

impl RenderOnce for Skeleton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let mut shape = div()
            .flex_none()
            .rounded(theme.radius_sm())
            .bg(theme.colors.muted);
        shape.style().refine(&self.style);
        shape.with_animation(
            self.id,
            // One clock for all, so that the parts of a page pulse together.
            Animation::new(PULSE)
                .repeat_synced()
                .with_max_fps(FRAMES_PER_SECOND),
            |shape, time| shape.opacity(pulse(time)),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{draw, measure};

    #[gpui::test]
    fn takes_the_given_size(cx: &mut TestAppContext) {
        let cx = draw(cx, || Skeleton::new("line").h_4().w_24());
        assert_eq!(measure(cx), (96., 16.));
    }

    #[test]
    fn pulses_between_full_and_half() {
        assert_eq!(pulse(0.), 1.);
        assert!((pulse(0.5) - 0.5).abs() < 1e-6);
        assert!((pulse(1.) - 1.).abs() < 1e-6);
    }
}
