use std::time::Duration;

use gpui::{
    App, ElementId, Hsla, IntoElement, Rems, RenderOnce, Role, SharedString, Styled,
    TimedTransformation, Transformation, Window, div, prelude::*, rems, svg,
};

use super::IconName;

const TURN: Duration = Duration::from_secs(1);

/// Turning circle for work of unknown length.
///
/// It stands still when the application asks GPUI for reduced motion. For work that
/// can be measured, use [`Progress`](super::Progress). A [`Button`](super::Button)
/// has its own [`loading`](super::Button::loading) state.
///
/// ```
/// # use ruxtui::Spinner;
/// Spinner::new("projects", "Loading projects");
/// ```
#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    label: SharedString,
    size: Rems,
    color: Option<Hsla>,
}

impl Spinner {
    /// Creates a 16px spinner. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            size: rems(1.),
            color: None,
        }
    }

    /// Sets the width and height.
    pub fn size(mut self, size: Rems) -> Self {
        self.size = size;
        self
    }

    /// Sets the color. Without it, the spinner takes the color of the text.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// The drawing alone, for controls that have their own label.
pub(crate) fn indicator(size: Rems, color: Hsla) -> impl IntoElement {
    svg()
        .data(IconName::LoaderCircle.svg())
        .flex_none()
        .size(size)
        .text_color(color)
        .with_timed_transformation(TimedTransformation::rotation(
            TURN,
            Transformation::default(),
        ))
}

impl RenderOnce for Spinner {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        div()
            .id(self.id)
            .role(Role::Status)
            .aria_label(self.label)
            .flex_none()
            .child(indicator(self.size, color))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, red};

    use super::*;
    use crate::components::testing::{draw, measure};

    #[gpui::test]
    fn has_the_size_of_an_icon(cx: &mut TestAppContext) {
        let small = draw(cx, || Spinner::new("spinner", "Loading"));
        assert_eq!(measure(small), (16., 16.));
        let large = draw(cx, || {
            Spinner::new("spinner", "Loading")
                .size(rems(2.))
                .color(red())
        });
        assert_eq!(measure(large), (32., 32.));
    }
}
