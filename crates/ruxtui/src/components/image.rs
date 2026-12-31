use gpui::{
    AnyElement, App, ElementId, ImageSource, IntoElement, ObjectFit, RenderOnce, Role,
    SharedString, Styled, Window, div, img, prelude::*, rems,
};

use super::{Icon, IconName, Skeleton};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text},
};

const DEFAULT_RATIO: f32 = 16. / 9.;

/// Picture that keeps its proportion while it loads, and says what it was if it fails.
///
/// It fills the width of its container, and its height comes from
/// [`ratio`](Self::ratio), so the content around it never moves. To give the same
/// proportion to something else, use `aspect_ratio` of GPUI.
///
/// To load images from the internet, set an HTTP client in your GPUI application.
///
/// ```
/// # use ruxtui::Image;
/// Image::new("cover", "A lake at sunrise", "https://example.com/lake.jpg").ratio(4. / 3.);
/// ```
#[derive(IntoElement)]
pub struct Image {
    id: ElementId,
    description: SharedString,
    source: ImageSource,
    ratio: f32,
    fit: ObjectFit,
}

impl Image {
    /// Creates an image of 16 by 9. Screen readers announce `description`, which also
    /// shows if the image fails. The `id` must be unique in the window.
    pub fn new(
        id: impl Into<ElementId>,
        description: impl Into<SharedString>,
        source: impl Into<ImageSource>,
    ) -> Self {
        Self {
            id: id.into(),
            description: description.into(),
            source: source.into(),
            ratio: DEFAULT_RATIO,
            fit: ObjectFit::Cover,
        }
    }

    /// Sets the width divided by the height.
    ///
    /// # Panics
    ///
    /// If `ratio` is not greater than 0.
    pub fn ratio(mut self, ratio: f32) -> Self {
        assert!(ratio > 0., "the ratio of an image must be greater than 0");
        self.ratio = ratio;
        self
    }

    /// Sets how the picture fits the space. By default it covers it, and what does not
    /// fit is cut.
    pub fn fit(mut self, fit: ObjectFit) -> Self {
        self.fit = fit;
        self
    }
}

impl RenderOnce for Image {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let radius = theme.radius;
        let skeleton = (self.id.clone(), "loading");
        let description = self.description.clone();
        let loading = move || -> AnyElement {
            Skeleton::new(skeleton.clone())
                .size_full()
                .rounded(radius)
                .into_any_element()
        };
        let fallback = move || -> AnyElement {
            div()
                .debug_selector(|| "ruxtui-image-fallback".into())
                .flex()
                .flex_col()
                .size_full()
                .items_center()
                .justify_center()
                .gap(space::SM)
                .p(space::MD)
                .overflow_hidden()
                .child(Icon::new(IconName::ImageOff).size(rems(1.25)))
                .child(div().max_w_full().truncate().child(description.clone()))
                .into_any_element()
        };

        div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(self.description)
            .relative()
            .w_full()
            .aspect_ratio(self.ratio)
            .overflow_hidden()
            .rounded(radius)
            .bg(theme.colors.muted)
            .text_color(theme.colors.muted_foreground)
            .text_token(text::XS)
            .child(
                img(self.source)
                    .debug_selector(|| "ruxtui-image-picture".into())
                    // In the flow it would take its own height and lose the bottom.
                    .absolute()
                    .inset_0()
                    .size_full()
                    .rounded(radius)
                    .object_fit(self.fit)
                    .with_loading(loading)
                    .with_fallback(fallback),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{ImageFormat, TestAppContext, px};

    use super::*;
    use crate::components::testing::{draw, measure, size_of};

    fn picture() -> Arc<gpui::Image> {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><path d="M0 0h40v40H0z"/></svg>"#;
        Arc::new(gpui::Image::from_bytes(ImageFormat::Svg, svg.into()))
    }

    #[gpui::test]
    fn the_height_comes_from_the_ratio(cx: &mut TestAppContext) {
        for (ratio, height) in [(16. / 9., 180.), (1., 320.), (2., 160.)] {
            let cx = draw(cx, move || {
                div().w(px(320.)).child(
                    Image::new("cover", "A square", picture())
                        .ratio(ratio)
                        .fit(ObjectFit::Contain),
                )
            });
            cx.run_until_parked();
            assert_eq!(measure(cx), (320., height));
            assert_eq!(size_of(cx, "ruxtui-image-picture"), (320., height));
            assert!(cx.debug_bounds("ruxtui-image-fallback").is_none());
        }
    }

    #[gpui::test]
    fn a_failed_image_keeps_its_space_and_says_what_it_was(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div()
                .w(px(320.))
                .child(Image::new("cover", "A lake at sunrise", "missing.png"))
        });
        cx.run_until_parked();
        assert_eq!(measure(cx), (320., 180.));
        assert!(cx.debug_bounds("ruxtui-image-fallback").is_some());
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        assert!(tree.contains(r#""role": "Image""#), "{tree}");
        assert!(tree.contains(r#""label": "A lake at sunrise""#), "{tree}");
    }

    #[test]
    #[should_panic(expected = "greater than 0")]
    fn refuses_an_empty_ratio() {
        let _ = Image::new("cover", "Nothing", "missing.png").ratio(0.);
    }
}
