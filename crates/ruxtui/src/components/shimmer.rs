use std::{ops::Range, time::Duration};

use gpui::{
    Animation, AnimationExt as _, App, ElementId, HighlightStyle, Hsla, IntoElement, RenderOnce,
    Role, SharedString, StyleRefinement, Styled, StyledText, Window, div, prelude::*,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::ActiveTheme;

const SWEEP: Duration = Duration::from_secs(2);
/// Half of the light, as a part of the text.
const SPREAD: f32 = 0.3;

/// Text with a light that passes over it, for work whose end is not known, such as an
/// answer that is on its way.
///
/// Screen readers announce the text. The light stands still when the application asks
/// GPUI for reduced motion. For work without words, use [`Spinner`](super::Spinner).
///
/// [`Styled`] methods adjust the text, for example `.text_sm()`.
///
/// ```
/// # use ruxtui::Shimmer;
/// Shimmer::new("thinking", "Thinking...");
/// ```
#[derive(IntoElement)]
pub struct Shimmer {
    id: ElementId,
    text: SharedString,
    style: StyleRefinement,
}

impl Shimmer {
    /// Creates a text with the light. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for Shimmer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Color of each character when the light is `progress` of the way.
fn lights(
    text: &str,
    progress: f32,
    base: Hsla,
    light: Hsla,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let count = text.graphemes(true).count();
    // It starts before the text and ends after it, so that a sweep joins the next one.
    let center = -SPREAD + progress * (1. + 2. * SPREAD);
    text.grapheme_indices(true)
        .enumerate()
        .filter_map(|(place, (start, letter))| {
            let position = (place as f32 + 0.5) / count as f32;
            let strength = 1. - (position - center).abs() / SPREAD;
            (strength > 0.).then(|| {
                let color = base.blend(light.opacity(strength));
                (start..start + letter.len(), color.into())
            })
        })
        .collect()
}

impl RenderOnce for Shimmer {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let (base, light) = (colors.muted_foreground, colors.foreground);
        let text = self.text.clone();
        let mut content = div()
            .id(self.id)
            .role(Role::Status)
            .aria_label(self.text.clone())
            .text_color(base);
        content.style().refine(&self.style);
        if cx.reduce_motion() {
            return content.child(self.text).into_any_element();
        }
        content
            .child(div().with_animation(
                "sweep",
                Animation::new(SWEEP).repeat(),
                move |this, progress| {
                    let lights = lights(&text, progress, base, light);
                    this.child(StyledText::new(text.clone()).with_highlights(lights))
                },
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, black, px, white};

    use super::*;
    use crate::components::testing::{draw, measure};

    #[test]
    fn the_light_crosses_the_text() {
        let text = "Thinking a lot";
        assert!(lights(text, 0., black(), white()).is_empty());
        assert!(lights(text, 1., black(), white()).is_empty());
        let middle = lights(text, 0.5, black(), white());
        assert!(middle.first().unwrap().0.start > 0);
        assert!(middle.last().unwrap().0.end < text.len());
        let lightness: Vec<_> = middle
            .iter()
            .map(|(_, style)| style.color.unwrap().l)
            .collect();
        let brightest = lightness.iter().copied().fold(0., f32::max);
        assert!(brightest > 0.8, "{lightness:?}");
        assert!(lightness[0] < 0.4, "{lightness:?}");
    }

    #[test]
    fn letters_of_several_bytes_stay_whole() {
        let text = "Pensé 👩‍🚀 ação";
        for (range, _) in lights(text, 0.6, black(), white()) {
            assert!(text.get(range.clone()).is_some(), "{range:?}");
        }
        assert!(lights("", 0.5, black(), white()).is_empty());
    }

    #[gpui::test]
    fn is_as_large_as_its_text(cx: &mut TestAppContext) {
        let plain = measure(draw(cx, || "Thinking..."));
        let shimmer = measure(draw(cx, || Shimmer::new("thinking", "Thinking...")));
        assert_eq!(shimmer, plain);
        let padded = measure(draw(cx, || {
            Shimmer::new("thinking", "Thinking...").pt(px(10.))
        }));
        assert_eq!(padded.1, plain.1 + 10.);
        cx.update(|cx| cx.set_reduce_motion(true));
        let still = measure(draw(cx, || Shimmer::new("thinking", "Thinking...")));
        assert_eq!(still, plain);
    }
}
