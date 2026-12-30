use gpui::{
    AnyElement, App, ElementId, ImageSource, IntoElement, ObjectFit, RenderOnce, Role,
    SharedString, Styled, Window, div, img, prelude::*, px,
};

use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text},
};

/// Picture of a person, or their initials.
///
/// The initials show while the image loads, when it fails and when there is none.
/// To load images from the internet, set an HTTP client in your GPUI application.
///
/// ```
/// # use ruxtui::Avatar;
/// Avatar::new("author", "Ana Souza").image("https://example.com/ana.png");
/// ```
#[derive(IntoElement)]
pub struct Avatar {
    id: ElementId,
    name: SharedString,
    image: Option<ImageSource>,
    size: ControlSize,
}

impl Avatar {
    /// Creates an avatar with the initials of `name`, which screen readers announce.
    /// The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            image: None,
            size: ControlSize::default(),
        }
    }

    /// Sets the image. It is cropped to fill the circle.
    pub fn image(mut self, image: impl Into<ImageSource>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// Sets the size: 24, 32 or 40px.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
}

/// First letters of the first and the last word.
fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next();
    let last = words.next_back();
    first
        .into_iter()
        .chain(last)
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_uppercase)
        .collect()
}

impl RenderOnce for Avatar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let (side, font) = match self.size {
            ControlSize::Sm => (space::XL, text::XS),
            ControlSize::Md => (ControlSize::Md.height(), text::BASE),
            ControlSize::Lg => (space::XXL, text::BASE),
        };
        let initials = SharedString::from(initials(&self.name));
        let fallback = move || -> AnyElement {
            div()
                .debug_selector(|| "ruxtui-avatar-initials".into())
                .flex()
                .size_full()
                .items_center()
                .justify_center()
                .child(initials.clone())
                .into_any_element()
        };

        div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(self.name)
            .flex_none()
            .size(side)
            .rounded(px(999.))
            .overflow_hidden()
            .bg(colors.muted)
            .text_color(colors.muted_foreground)
            .text_token(font)
            .map(|this| match self.image {
                Some(image) => this.child(
                    img(image)
                        .size_full()
                        .rounded(px(999.))
                        .object_fit(ObjectFit::Cover)
                        .with_loading(fallback.clone())
                        .with_fallback(fallback),
                ),
                None => this.child(fallback()),
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{draw, measure};

    #[test]
    fn initials_come_from_the_first_and_last_words() {
        for (name, expected) in [
            ("Ana Souza", "AS"),
            ("ana maria  de souza ", "AS"),
            ("Ana", "A"),
            ("élodie", "É"),
            ("", ""),
        ] {
            assert_eq!(initials(name), expected);
        }
    }

    #[gpui::test]
    fn is_a_circle_in_three_sizes(cx: &mut TestAppContext) {
        for (size, side) in [
            (ControlSize::Sm, 24.),
            (ControlSize::Md, 32.),
            (ControlSize::Lg, 40.),
        ] {
            let cx = draw(cx, move || Avatar::new("avatar", "Ana Souza").size(size));
            assert_eq!(measure(cx), (side, side));
        }
    }

    #[gpui::test]
    fn shows_the_initials_when_the_image_fails(cx: &mut TestAppContext) {
        let cx = draw(cx, || Avatar::new("avatar", "Ana").image("missing.png"));
        cx.run_until_parked();
        assert!(cx.debug_bounds("ruxtui-avatar-initials").is_some());
        assert_eq!(measure(cx), (32., 32.));
    }
}
