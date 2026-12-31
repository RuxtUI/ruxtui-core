use std::sync::Arc;

use gpui::{
    App, ElementId, FontFeatures, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StyleRefinement, Styled, Window, div, prelude::*, px, rems,
};

use super::selection;
use crate::{
    ActiveTheme,
    tokens::{TextSize, TextToken as _, space, text, weight},
};

/// Importance of a [`Heading`]. A page starts with [`One`](Self::One) and does not skip
/// levels, because screen readers use them to move through the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeadingLevel {
    /// Title of the page, 30px.
    One,
    /// Section, 24px.
    #[default]
    Two,
    /// Part of a section, 20px.
    Three,
    /// Smallest title, 16px.
    Four,
}

impl HeadingLevel {
    fn number(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
        }
    }

    fn text(self) -> TextSize {
        let size = |size: f32, line_height: f32| TextSize {
            size: rems(size),
            line_height: rems(line_height),
        };
        match self {
            Self::One => text::DISPLAY,
            Self::Two => size(1.5, 2.),
            Self::Three => size(1.25, 1.75),
            Self::Four => text::LG,
        }
    }
}

/// Title of a page or of a part of it.
///
/// [`Styled`] methods adjust it, for example `.mt_6()`.
///
/// ```
/// # use ruxtui::{Heading, HeadingLevel};
/// Heading::new("title", "Release notes").level(HeadingLevel::One);
/// ```
#[derive(IntoElement)]
pub struct Heading {
    id: ElementId,
    text: SharedString,
    level: HeadingLevel,
    style: StyleRefinement,
}

impl Heading {
    /// Creates a heading of the second level. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            level: HeadingLevel::default(),
            style: StyleRefinement::default(),
        }
    }

    /// Sets the level.
    pub fn level(mut self, level: HeadingLevel) -> Self {
        self.level = level;
        self
    }
}

impl Styled for Heading {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Heading {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut heading = div()
            .id(self.id)
            .role(Role::Heading)
            .aria_level(self.level.number())
            .aria_label(self.text.clone())
            .text_token(self.level.text())
            .font_weight(weight::SEMIBOLD)
            .child(selection::text(self.text));
        heading.style().refine(&self.style);
        heading
    }
}

/// Appearance of a [`Paragraph`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParagraphVariant {
    /// Running text.
    #[default]
    Body,
    /// Opening of a page, larger and softer.
    Lead,
    /// Supporting text.
    Muted,
    /// Smallest text, for notes and captions.
    Small,
    /// Words of someone else, with a line beside them.
    Quote,
}

/// Block of text that wraps.
///
/// [`Styled`] methods adjust it, for example `.max_w(px(560.))`.
///
/// ```
/// # use ruxtui::{Paragraph, ParagraphVariant};
/// Paragraph::new("Everything that changed since the last version.")
///     .variant(ParagraphVariant::Lead);
/// ```
#[derive(IntoElement)]
pub struct Paragraph {
    text: SharedString,
    variant: ParagraphVariant,
    style: StyleRefinement,
}

impl Paragraph {
    /// Creates a paragraph of running text.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            variant: ParagraphVariant::default(),
            style: StyleRefinement::default(),
        }
    }

    /// Sets the appearance.
    pub fn variant(mut self, variant: ParagraphVariant) -> Self {
        self.variant = variant;
        self
    }
}

impl Styled for Paragraph {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Paragraph {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let paragraph = div().min_w_0();
        let mut paragraph = match self.variant {
            ParagraphVariant::Body => paragraph.text_token(text::BASE),
            ParagraphVariant::Lead => paragraph
                .text_token(text::LG)
                .text_color(colors.muted_foreground),
            ParagraphVariant::Muted => paragraph
                .text_token(text::BASE)
                .text_color(colors.muted_foreground),
            ParagraphVariant::Small => paragraph
                .text_token(text::XS)
                .text_color(colors.muted_foreground),
            ParagraphVariant::Quote => paragraph
                .text_token(text::BASE)
                .pl(space::LG)
                .border_l_2()
                .border_color(colors.border),
        }
        .child(selection::text(self.text));
        paragraph.style().refine(&self.style);
        paragraph
    }
}

/// Short piece of code inside a text, such as a command or a file name.
///
/// ```
/// # use ruxtui::Code;
/// Code::new("cargo add ruxtui");
/// ```
#[derive(IntoElement)]
pub struct Code {
    text: SharedString,
}

impl Code {
    /// Creates a piece of code.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

/// Fixed width text in the font of the theme. Ligatures would hide what was typed, and
/// Geist Mono keeps them under `liga`, which `FontFeatures::disable_ligatures` leaves on.
pub(crate) fn monospace<E: Styled>(element: E, cx: &App) -> E {
    element
        .font_family(cx.theme().mono_font_family.clone())
        .font_features(FontFeatures(Arc::new(vec![
            ("calt".into(), 0),
            ("liga".into(), 0),
        ])))
}

impl RenderOnce for Code {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let code = div()
            .flex_none()
            .px(rems(0.3))
            .rounded(theme.radius * 0.6)
            .bg(theme.colors.muted)
            .text_token(text::SM)
            .whitespace_nowrap()
            .child(selection::text(self.text));
        monospace(code, cx)
    }
}

/// List of short texts, with dots or numbers.
///
/// ```
/// # use ruxtui::TextList;
/// TextList::new("steps")
///     .ordered(true)
///     .items(["Open the settings", "Pick a theme"]);
/// ```
#[derive(IntoElement)]
pub struct TextList {
    id: ElementId,
    items: Vec<SharedString>,
    ordered: bool,
}

impl TextList {
    /// Creates an empty list with dots. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            ordered: false,
        }
    }

    /// Sets the items, in the order they appear.
    pub fn items<T: Into<SharedString>>(mut self, items: impl IntoIterator<Item = T>) -> Self {
        self.items = items.into_iter().map(Into::into).collect();
        self
    }

    /// Shows a number instead of a dot, for steps where the order matters.
    pub fn ordered(mut self, ordered: bool) -> Self {
        self.ordered = ordered;
        self
    }
}

impl RenderOnce for TextList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = cx.theme().colors.muted_foreground;
        let count = self.items.len();
        let ordered = self.ordered;
        let marker = move |index: usize| {
            // Wide enough for every number, so that the texts line up.
            let digits = if ordered { count.to_string().len() } else { 1 };
            let marker = div()
                .flex()
                .flex_none()
                .w(rems(0.6 * digits as f32 + 0.3))
                .text_color(color);
            if ordered {
                marker.justify_end().child(format!("{}.", index + 1))
            } else {
                marker
                    .items_center()
                    .h(text::BASE.line_height)
                    .child(div().size(rems(0.3125)).rounded(px(999.)).bg(color))
            }
        };
        div()
            .id(self.id)
            .role(Role::List)
            .flex()
            .flex_col()
            .gap(space::SM)
            .text_token(text::BASE)
            .children(self.items.into_iter().enumerate().map(|(index, item)| {
                div()
                    .id(index)
                    .role(Role::ListItem)
                    .aria_label(item.clone())
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .debug_selector(move || format!("ruxtui-text-item-{index}"))
                    .flex()
                    .gap(space::SM)
                    .child(marker(index))
                    .child(div().flex_1().min_w_0().child(selection::text(item)))
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{draw, measure};

    fn height(cx: &mut TestAppContext, build: impl Fn() -> gpui::AnyElement + 'static) -> f32 {
        measure(draw(cx, move || div().w(px(200.)).child(build()))).1
    }

    #[gpui::test]
    fn each_level_is_smaller_than_the_one_before(cx: &mut TestAppContext) {
        let heights = [
            HeadingLevel::One,
            HeadingLevel::Two,
            HeadingLevel::Three,
            HeadingLevel::Four,
        ]
        .map(|level| {
            height(cx, move || {
                Heading::new("title", "Notes")
                    .level(level)
                    .into_any_element()
            })
        });
        assert_eq!(heights, [36., 32., 28., 24.]);
    }

    #[gpui::test]
    fn paragraphs_wrap_and_take_styles(cx: &mut TestAppContext) {
        const TEXT: &str = "Everything that changed since the last version of the library.";
        for variant in [
            ParagraphVariant::Body,
            ParagraphVariant::Lead,
            ParagraphVariant::Muted,
            ParagraphVariant::Small,
            ParagraphVariant::Quote,
        ] {
            let build = move |text| Paragraph::new(text).variant(variant);
            let one = height(cx, move || build("Short").into_any_element());
            let many = height(cx, move || build(TEXT).into_any_element());
            assert!(many >= one * 2., "{variant:?}: {one} and {many}");
            let padded = height(cx, move || build("Short").pt(px(10.)).into_any_element());
            assert_eq!(padded, one + 10.);
        }
        let padded = height(cx, || {
            Heading::new("title", "Notes")
                .pt(px(10.))
                .into_any_element()
        });
        assert_eq!(padded, 42.);
    }

    #[gpui::test]
    fn code_fits_in_a_line_of_text(cx: &mut TestAppContext) {
        let cx = draw(cx, || Code::new("cargo run"));
        assert!(measure(cx).1 <= 20.);
    }

    #[gpui::test]
    fn the_texts_of_a_list_line_up(cx: &mut TestAppContext) {
        for ordered in [false, true] {
            let cx = draw(cx, move || {
                TextList::new("list")
                    .ordered(ordered)
                    .items((0..10).map(|index| format!("Item {index}")))
            });
            let first = cx.debug_bounds("ruxtui-text-item-0").unwrap();
            let last = cx.debug_bounds("ruxtui-text-item-9").unwrap();
            assert_eq!(first.size.height, px(20.));
            assert_eq!(last.top() - first.top(), px(9. * 28.));
        }
    }

    #[gpui::test]
    fn screen_readers_get_the_structure(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div()
                .child(Heading::new("title", "Notes"))
                .child(TextList::new("list").items(["One", "Two"]))
        });
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap();
        for expected in [
            "\"Heading\"",
            "\"Notes\"",
            "\"List\"",
            "\"ListItem\"",
            "\"Two\"",
        ] {
            assert!(tree.contains(expected), "{expected} in {tree}");
        }
    }
}
