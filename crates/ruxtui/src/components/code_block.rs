use std::ops::Range;

use gpui::{
    App, ElementId, HighlightStyle, IntoElement, RenderOnce, Role, SharedString, StyleRefinement,
    Styled, StyledText, Window, div, prelude::*,
};

use super::{CopyButton, ScrollArea, ScrollAxes, selection, typography::monospace};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text},
};

/// Code to read and copy.
///
/// It is as tall as the code, and long lines scroll to the side. The library does not
/// know any language: to color the code, pass what a highlighter found to
/// [`highlights`](Self::highlights).
///
/// ```
/// # use ruxtui::CodeBlock;
/// CodeBlock::new("example", "fn main() {\n    println!(\"Hello\");\n}")
///     .title("main.rs")
///     .line_numbers(1);
/// ```
#[derive(IntoElement)]
pub struct CodeBlock {
    id: ElementId,
    code: SharedString,
    title: SharedString,
    first_line: Option<usize>,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    style: StyleRefinement,
}

impl CodeBlock {
    /// Creates a block. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, code: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            code: code.into(),
            title: SharedString::default(),
            first_line: None,
            highlights: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Shows a text over the code, such as the name of the file or of the language.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Numbers the lines, starting from this number.
    pub fn line_numbers(mut self, first: usize) -> Self {
        self.first_line = Some(first);
        self
    }

    /// Sets the look of parts of the code, by their positions in bytes. They go in order.
    /// A part that overlaps the one before, or does not fit in the code, is left out.
    ///
    /// ```
    /// # use gpui::{HighlightStyle, rgb};
    /// # use ruxtui::CodeBlock;
    /// CodeBlock::new("example", "let total = 3;")
    ///     .highlights([(0..3, HighlightStyle::color(rgb(0x257de0).into()))]);
    /// ```
    pub fn highlights(
        mut self,
        highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
    ) -> Self {
        self.highlights = highlights.into_iter().collect();
        self
    }
}

impl Styled for CodeBlock {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// GPUI panics with ranges out of order or in the middle of a letter.
pub(super) fn usable(
    code: &str,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut end = 0;
    highlights
        .into_iter()
        .filter(|(range, _)| {
            let fits = range.start >= end && !range.is_empty() && code.get(range.clone()).is_some();
            if fits {
                end = range.end;
            }
            fits
        })
        .collect()
}

fn numbers(first: usize, code: &str) -> String {
    let lines = code.split('\n').count();
    (first..first.saturating_add(lines))
        .map(|line| line.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

impl RenderOnce for CodeBlock {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let name = if self.title.is_empty() {
            "Code".into()
        } else {
            self.title.clone()
        };
        let code = SharedString::from(self.code.trim_end_matches('\n').to_owned());
        let gutter = self.first_line.map(|first| {
            div()
                .debug_selector(|| "ruxtui-code-block-numbers".into())
                .flex_none()
                .pl(space::LG)
                .pb(space::MD)
                .text_right()
                .text_color(colors.muted_foreground)
                .child(numbers(first, &code))
        });
        let highlights = usable(&code, self.highlights);
        let lines = div()
            .debug_selector(|| "ruxtui-code-block-lines".into())
            .px(space::LG)
            // Inside, so that the scrollbar does not cover the last line.
            .pb(space::MD)
            .whitespace_nowrap()
            .child(selection::styled(
                code.clone(),
                StyledText::new(code).with_highlights(highlights),
            ));

        let mut root = div()
            .id(self.id)
            .debug_selector(|| "ruxtui-code-block".into())
            .role(Role::Group)
            .aria_label(name.clone())
            .flex()
            .flex_col()
            .w_full()
            .rounded(theme.radius)
            .bg(colors.muted.opacity(0.5))
            .border_1()
            .border_color(colors.border);
        root.style().refine(&self.style);
        root.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(space::SM)
                .pl(space::LG)
                .pr(space::XS)
                .py(space::XS)
                .text_token(text::XS)
                .text_color(colors.muted_foreground)
                .child(div().min_w_0().truncate().child(self.title))
                .child(CopyButton::new("copy", self.code).size(ControlSize::Sm)),
        )
        .child(
            monospace(div(), cx)
                .flex()
                .text_token(text::SM)
                .children(gutter)
                .child(
                    div().flex_1().min_w_0().child(
                        ScrollArea::new("code", name)
                            .axes(ScrollAxes::Horizontal)
                            .child(lines),
                    ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px, red};

    use super::*;
    use crate::components::testing::{draw, size_of};

    #[gpui::test]
    fn numbers_line_up_with_the_code(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            CodeBlock::new("code", "one\ntwo\nthree\n")
                .w(px(300.))
                .line_numbers(9)
        });
        let numbers = size_of(cx, "ruxtui-code-block-numbers");
        let lines = size_of(cx, "ruxtui-code-block-lines");
        assert_eq!(numbers.1, lines.1);
        assert_eq!(numbers.1, 3. * 18. + 12.);
        assert_eq!(super::numbers(9, "a\nb\nc"), "9\n10\n11");
    }

    #[gpui::test]
    fn long_lines_do_not_make_it_wider(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            CodeBlock::new("code", "x".repeat(400))
                .title("long.txt")
                .w(px(300.))
        });
        assert_eq!(size_of(cx, "ruxtui-code-block").0, 300.);
        assert!(cx.debug_bounds("ruxtui-code-block-numbers").is_none());
    }

    #[gpui::test]
    fn copies_everything(cx: &mut TestAppContext) {
        let cx = draw(cx, || CodeBlock::new("code", "a\nb\n").w(px(300.)));
        crate::components::testing::press(cx, "tab enter");
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("a\nb\n"));
    }

    #[gpui::test]
    fn leaves_out_highlights_that_do_not_fit(cx: &mut TestAppContext) {
        let style = HighlightStyle::color(red());
        let parts =
            |ranges: &[Range<usize>]| ranges.iter().map(|part| (part.clone(), style)).collect();
        let kept: Vec<_> = usable("é = 1", parts(&[0..1, 0..2, 1..3, 3..4, 4..4, 5..9]))
            .into_iter()
            .map(|(range, _)| range)
            .collect();
        assert_eq!(kept, [0..2, 3..4]);
        draw(cx, move || {
            CodeBlock::new("code", "é = 1").highlights([(1..90, style), (0..2, style)])
        });
    }
}
