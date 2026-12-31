use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, RenderOnce, Role, SharedString, StyleRefinement, Styled, Window,
    div, prelude::*, rems,
};

use super::{ScrollArea, ScrollAxes, typography::monospace};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text},
};
use lines::{Kind, Part};

mod lines;

/// Texts of the interface of a [`Diff`], to translate them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffNames {
    /// Goes after the number of added lines, for screen readers.
    pub added: SharedString,
    /// Goes after the number of removed lines, for screen readers.
    pub removed: SharedString,
    /// Goes after the number of lines that are not shown.
    pub unchanged: SharedString,
    /// Shown when the texts are the same.
    pub empty: SharedString,
}

impl Default for DiffNames {
    fn default() -> Self {
        Self {
            added: "added".into(),
            removed: "removed".into(),
            unchanged: "unchanged lines".into(),
            empty: "No changes".into(),
        }
    }
}

/// The lines that changed between two versions of a text.
///
/// The removed lines have a minus sign and the added ones have a plus sign. It shows a few
/// lines around each change and leaves out the others. Line endings do not count as a
/// change.
///
/// ```
/// # use ruxtui::Diff;
/// Diff::new("changes", "port = 80\n", "port = 8080\n").title("server.toml");
/// ```
#[derive(IntoElement)]
pub struct Diff {
    id: ElementId,
    before: SharedString,
    after: SharedString,
    title: SharedString,
    context: usize,
    names: DiffNames,
    style: StyleRefinement,
}

impl Diff {
    /// Compares two versions of a text. The `id` must be unique in the window.
    pub fn new(
        id: impl Into<ElementId>,
        before: impl Into<SharedString>,
        after: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            before: before.into(),
            after: after.into(),
            title: SharedString::default(),
            context: 3,
            names: DiffNames::default(),
            style: StyleRefinement::default(),
        }
    }

    /// Shows a text over the lines, such as the name of the file.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Sets how many unchanged lines to show around each change. The default is 3. Use
    /// `usize::MAX` to show the whole text.
    pub fn context(mut self, lines: usize) -> Self {
        self.context = lines;
        self
    }

    /// Translates the texts of the interface.
    pub fn names(mut self, names: DiffNames) -> Self {
        self.names = names;
        self
    }
}

impl Styled for Diff {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What was compared last, because comparing on every frame would be slow.
#[derive(Default)]
struct Compared {
    before: SharedString,
    after: SharedString,
    context: usize,
    changes: Rc<Changes>,
}

#[derive(Default)]
struct Changes {
    parts: Vec<Part>,
    added: usize,
    removed: usize,
}

impl Compared {
    fn new(before: SharedString, after: SharedString, context: usize) -> Self {
        let lines = lines::compare(&before, &after);
        let count = |kind| lines.iter().filter(|line| line.kind == kind).count();
        let (added, removed) = (count(Kind::Added), count(Kind::Removed));
        Self {
            before,
            after,
            context,
            changes: Rc::new(Changes {
                parts: lines::shorten(lines, context),
                added,
                removed,
            }),
        }
    }
}

impl Diff {
    fn changes(&self, window: &mut Window, cx: &mut App) -> Rc<Changes> {
        let state =
            window.use_keyed_state((self.id.clone(), "changes"), cx, |_, _| Compared::default());
        let last = state.read(cx);
        if last.before == self.before && last.after == self.after && last.context == self.context {
            return last.changes.clone();
        }
        let compared = Compared::new(self.before.clone(), self.after.clone(), self.context);
        let changes = compared.changes.clone();
        state.update(cx, |state, _| *state = compared);
        changes
    }
}

fn last_number(parts: &[Part]) -> usize {
    parts
        .iter()
        .filter_map(|part| match part {
            Part::Line(line) => line.before.max(line.after),
            Part::Skipped(_) => None,
        })
        .max()
        .unwrap_or_default()
}

impl RenderOnce for Diff {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let changes = self.changes(window, cx);
        let same = changes.added + changes.removed == 0;
        let theme = cx.theme();
        let colors = &theme.colors;
        let (muted, skipped) = (colors.muted_foreground, colors.muted.opacity(0.5));
        let paint = |kind| match kind {
            Kind::Same => (" ", muted, None),
            Kind::Added => ("+", colors.success, Some(theme.tint(colors.success))),
            Kind::Removed => (
                "-",
                colors.destructive,
                Some(theme.tint(colors.destructive)),
            ),
        };
        let counts = format!(
            "{} {}, {} {}",
            changes.added, self.names.added, changes.removed, self.names.removed
        );
        let label = SharedString::from(match (self.title.is_empty(), same) {
            (true, true) => self.names.empty.to_string(),
            (true, false) => counts,
            (false, true) => format!("{}: {}", self.title, self.names.empty),
            (false, false) => format!("{}: {counts}", self.title),
        });

        let row = || div().flex().flex_none().h(text::SM.line_height);
        // The font has a fixed width, of 0.6 of its size.
        let digits = last_number(&changes.parts).to_string().len();
        let width = text::SM.size * (0.65 * digits as f32);
        let number = |number: Option<usize>| {
            div()
                .w(width)
                .text_right()
                .children(number.map(|number| number.to_string()))
        };
        let gutter = changes.parts.iter().map(|part| match part {
            Part::Skipped(_) => row().bg(skipped),
            Part::Line(line) => {
                let (sign, color, fill) = paint(line.kind);
                row()
                    .gap(space::SM)
                    .pl(space::MD)
                    .text_color(color)
                    .when_some(fill, |this, fill| this.bg(fill))
                    .child(number(line.before))
                    .child(number(line.after))
                    .child(div().w(rems(0.8)).text_center().child(sign))
            }
        });
        let code = changes.parts.iter().map(|part| match part {
            Part::Skipped(count) => row()
                .px(space::SM)
                .bg(skipped)
                .text_color(muted)
                .child(format!("{count} {}", self.names.unchanged)),
            Part::Line(line) => row()
                .px(space::SM)
                .when_some(paint(line.kind).2, |this, fill| this.bg(fill))
                .child(line.text.clone()),
        });

        let header = (!self.title.is_empty()).then(|| {
            div()
                .debug_selector(|| "ruxtui-diff-header".into())
                .flex()
                .items_center()
                .justify_between()
                .gap(space::SM)
                .px(space::MD)
                .py(space::SM)
                .text_token(text::XS)
                .border_b_1()
                .border_color(colors.border)
                .child(div().min_w_0().truncate().child(self.title.clone()))
                .when(!same, |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_none()
                            .gap(space::SM)
                            .child(
                                div()
                                    .text_color(colors.success)
                                    .child(format!("+{}", changes.added)),
                            )
                            .child(
                                div()
                                    .text_color(colors.destructive)
                                    .child(format!("-{}", changes.removed)),
                            ),
                    )
                })
        });
        let body = if same {
            div()
                .p(space::LG)
                .text_token(text::SM)
                .text_color(muted)
                .text_center()
                .child(self.names.empty.clone())
        } else {
            monospace(div(), cx)
                .flex()
                .py(space::SM)
                .text_token(text::SM)
                .child(
                    div()
                        .debug_selector(|| "ruxtui-diff-gutter".into())
                        .flex()
                        .flex_col()
                        .flex_none()
                        .children(gutter),
                )
                .child(
                    div().flex_1().min_w_0().child(
                        ScrollArea::new("lines", label.clone())
                            .axes(ScrollAxes::Horizontal)
                            .child(
                                div()
                                    .debug_selector(|| "ruxtui-diff-lines".into())
                                    .flex()
                                    .flex_col()
                                    .min_w_full()
                                    .whitespace_nowrap()
                                    .children(code),
                            ),
                    ),
                )
        };

        let mut root = div()
            .id(self.id)
            .debug_selector(|| "ruxtui-diff".into())
            .role(Role::Group)
            .aria_label(label)
            .flex()
            .flex_col()
            .w_full()
            .overflow_hidden()
            .rounded(theme.radius)
            .bg(colors.background)
            .border_1()
            .border_color(colors.border);
        root.style().refine(&self.style);
        root.children(header).child(body)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{draw, measure, size_of};

    #[gpui::test]
    fn signs_line_up_with_the_lines(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            Diff::new("diff", "a\nb\nc\n", "a\nx\n\nc\n")
                .title("file.txt")
                .w(px(300.))
        });
        assert_eq!(size_of(cx, "ruxtui-diff-gutter").1, 5. * 18.);
        assert_eq!(size_of(cx, "ruxtui-diff-lines").1, 5. * 18.);
        assert!(cx.debug_bounds("ruxtui-diff-header").is_some());
    }

    #[gpui::test]
    fn long_lines_scroll_inside(cx: &mut TestAppContext) {
        let cx = draw(cx, || Diff::new("diff", "a", "x".repeat(400)).w(px(300.)));
        assert_eq!(size_of(cx, "ruxtui-diff").0, 300.);
        assert!(size_of(cx, "ruxtui-diff-lines").0 > 1000.);
        assert!(cx.debug_bounds("ruxtui-diff-header").is_none());
    }

    #[gpui::test]
    fn short_lines_fill_the_width(cx: &mut TestAppContext) {
        let cx = draw(cx, || Diff::new("diff", "a", "b").w(px(300.)));
        let total = size_of(cx, "ruxtui-diff-gutter").0 + size_of(cx, "ruxtui-diff-lines").0;
        assert!((total - 298.).abs() < 1., "{total}");
    }

    #[gpui::test]
    fn says_when_nothing_changed(cx: &mut TestAppContext) {
        let cx = draw(cx, || Diff::new("diff", "a\nb", "a\nb\n").title("a.txt"));
        assert!(cx.debug_bounds("ruxtui-diff-lines").is_none());
        assert!(measure(cx).1 > 0.);
    }

    #[gpui::test]
    fn follows_new_texts_and_context(cx: &mut TestAppContext) {
        use std::cell::Cell;
        let step = Rc::new(Cell::new(0));
        let seen = step.clone();
        let before = (0..30).map(|line| format!("{line}\n")).collect::<String>();
        let cx = draw(cx, move || {
            let after = before.replacen("15\n", "fifteen\n", 1);
            let names = DiffNames {
                unchanged: "linhas iguais".into(),
                ..DiffNames::default()
            };
            match seen.get() {
                0 => Diff::new("diff", before.clone(), after),
                1 => Diff::new("diff", before.clone(), after).context(1),
                _ => Diff::new("diff", before.clone(), format!("new\n{after}")).context(1),
            }
            .names(names)
        });
        for (at, rows) in [(0, 10.), (1, 6.), (2, 8.)] {
            step.set(at);
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            assert_eq!(size_of(cx, "ruxtui-diff-lines").1, rows * 18.);
        }
    }
}
