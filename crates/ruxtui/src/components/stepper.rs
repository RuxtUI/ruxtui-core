use std::{cmp::Ordering, rc::Rc};

use gpui::{
    App, CursorStyle, Div, ElementId, Hsla, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Stateful, Styled, Window, div, prelude::*, px, rems, transparent_black,
};

use super::{Icon, IconName, focus};
use crate::{
    ActiveTheme, Theme,
    tokens::{TextToken as _, space, text, weight},
};

/// Large enough to make the marker a circle at any size of text.
const ROUND: f32 = 999.;
const LINE: f32 = 1.;
/// Names the part of a step that reacts to the pointer over any of it.
const GROUP: &str = "ruxtui-step";

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Where a step is in the process.
#[derive(Clone, Copy, PartialEq)]
enum Progress {
    Done,
    Current,
    Upcoming,
}

impl Progress {
    fn of(index: usize, current: usize) -> Self {
        match index.cmp(&current) {
            Ordering::Less => Self::Done,
            Ordering::Equal => Self::Current,
            Ordering::Greater => Self::Upcoming,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Current => "current step",
            Self::Upcoming => "upcoming",
        }
    }
}

/// One step of a [`Stepper`].
///
/// ```
/// # use ruxtui::Step;
/// Step::new("Payment")
///     .description("Card or bank transfer")
///     .invalid(true);
/// ```
pub struct Step {
    title: SharedString,
    description: Option<SharedString>,
    invalid: bool,
    disabled: bool,
}

impl Step {
    /// Creates a step with a title.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            invalid: false,
            disabled: false,
        }
    }

    /// Shows a text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Marks a step that has something to fix.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// When disabled, the user cannot choose the step. Its look stays the same.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn announcement(&self, progress: Progress) -> String {
        let error = if self.invalid { ", has an error" } else { "" };
        format!("{}, {}{error}", self.title, progress.name())
    }
}

/// Steps of a process, and how far the user is.
///
/// It is controlled: the caller keeps the index of the current step. The steps
/// before it are done and the ones after it are upcoming.
///
/// With [`on_change`](Self::on_change) every step is a button, reached with Tab and
/// chosen with Enter or Space. Without it, the stepper only shows progress.
///
/// ```
/// # use ruxtui::{Step, Stepper};
/// Stepper::new("checkout", "Checkout")
///     .steps([
///         Step::new("Address"),
///         Step::new("Payment").description("Card or bank transfer"),
///         Step::new("Review"),
///     ])
///     .current(1)
///     .on_change(|index, _window, _cx| println!("{index}"));
/// ```
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    label: SharedString,
    steps: Vec<Step>,
    current: usize,
    vertical: bool,
    on_change: Option<ChangeHandler>,
}

impl Stepper {
    /// Creates an empty stepper. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            steps: Vec::new(),
            current: 0,
            vertical: false,
            on_change: None,
        }
    }

    /// Sets the steps, from the first to the last.
    pub fn steps(mut self, steps: impl IntoIterator<Item = Step>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    /// Sets the index of the current step. The number of steps means that all of
    /// them are done.
    pub fn current(mut self, index: usize) -> Self {
        self.current = index;
        self
    }

    /// Puts the steps in a column, with the text beside the numbers.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// Called with the index of the step the user chose.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

struct MarkerColors {
    fill: Hsla,
    hover: Hsla,
    border: Hsla,
    content: Hsla,
}

fn marker_colors(progress: Progress, invalid: bool, theme: &Theme) -> MarkerColors {
    let c = &theme.colors;
    let (fill, hover, border, content) = match (invalid, progress) {
        (true, Progress::Current) => (
            c.destructive,
            c.destructive.opacity(0.8),
            c.destructive,
            c.background,
        ),
        (true, _) => (
            theme.destructive_tint(),
            c.destructive
                .opacity(if theme.is_dark() { 0.3 } else { 0.2 }),
            c.destructive,
            c.destructive,
        ),
        (false, Progress::Upcoming) => (theme.control_fill(), c.muted, c.input, c.muted_foreground),
        (false, _) => (
            c.primary,
            c.primary.opacity(0.8),
            transparent_black(),
            c.primary_foreground,
        ),
    };
    MarkerColors {
        fill,
        hover,
        border,
        content,
    }
}

/// Circle with the number of the step, a check or a cross.
fn marker(
    index: usize,
    progress: Progress,
    invalid: bool,
    selectable: bool,
    focus_visible: bool,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let ring = theme.colors.ring;
    let colors = marker_colors(progress, invalid, theme);
    let icon = match (invalid, progress) {
        (true, _) => Some(IconName::X),
        (false, Progress::Done) => Some(IconName::Check),
        _ => None,
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(rems(2.))
        .rounded(px(ROUND))
        .border_1()
        .border_color(if focus_visible { ring } else { colors.border })
        .bg(colors.fill)
        .text_color(colors.content)
        .when(selectable, |this| {
            this.group_hover(GROUP, |style| style.bg(colors.hover))
        })
        .when(focus_visible, |this| {
            this.child(focus::ring(ring.opacity(0.5), px(ROUND)))
        })
        .map(|this| match icon {
            Some(icon) => this.child(Icon::new(icon)),
            None => this.child((index + 1).to_string()),
        })
}

/// Marker, lines to the steps around it, and text.
struct Layout {
    vertical: bool,
    first: bool,
    last: bool,
    line_before: Hsla,
    line_after: Hsla,
}

impl Layout {
    fn arrange(self, step: Stateful<Div>, marker: impl IntoElement, text: Div) -> Stateful<Div> {
        if self.vertical {
            return step
                .flex()
                .gap(space::MD)
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .flex_col()
                        .items_center()
                        .child(marker)
                        .when(!self.last, |this| {
                            this.child(
                                div()
                                    .flex_grow_1()
                                    .h(space::LG)
                                    .w(px(LINE))
                                    .my(space::XS)
                                    .bg(self.line_after),
                            )
                        }),
                )
                // Lines the title up with the center of the marker.
                .child(
                    text.flex_1()
                        .pt(rems(0.375))
                        .when(!self.last, |this| this.pb(space::LG)),
                );
        }
        let line = |hidden: bool, color: Hsla| {
            div()
                .flex_1()
                .h(px(LINE))
                .when(!hidden, |this| this.bg(color))
        };
        step.flex()
            .flex_col()
            .gap(space::SM)
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(line(self.first, self.line_before).mr(space::XS))
                    .child(marker)
                    .child(line(self.last, self.line_after).ml(space::XS)),
            )
            .child(text.px(space::XS).text_center())
    }
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            current, vertical, ..
        } = self;
        let count = self.steps.len();
        let mut steps = Vec::with_capacity(count);
        for (index, step) in self.steps.into_iter().enumerate() {
            let progress = Progress::of(index, current);
            let announcement = SharedString::from(step.announcement(progress));
            let on_change = self.on_change.clone().filter(|_| !step.disabled);
            let selectable = on_change.is_some();
            let focus = focus::handle(&(self.id.clone(), index.to_string()).into(), window, cx);
            let focus_visible = selectable && focus::is_visible(&focus, window);
            let marker = marker(index, progress, step.invalid, selectable, focus_visible, cx);

            let colors = &cx.theme().colors;
            let title_color = match (step.invalid, progress) {
                (true, _) => colors.destructive,
                (false, Progress::Upcoming) => colors.muted_foreground,
                (false, _) => colors.foreground,
            };
            let line = |done: bool| if done { colors.primary } else { colors.border };
            let layout = Layout {
                vertical,
                first: index == 0,
                last: index + 1 == count,
                line_before: line(index <= current),
                line_after: line(index < current),
            };
            let text = div()
                .min_w_0()
                .child(
                    div()
                        .font_weight(weight::MEDIUM)
                        .text_color(title_color)
                        .child(step.title),
                )
                .children(step.description.clone().map(|description| {
                    div().text_color(colors.muted_foreground).child(description)
                }));

            let describe = |element: Stateful<Div>| {
                element
                    .aria_label(announcement.clone())
                    .when_some(step.description.clone(), |this, description| {
                        this.aria_description(description)
                    })
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
            };
            let content = div()
                .id("step")
                .debug_selector(move || format!("ruxtui-step-{index}"))
                .when(step.disabled && self.on_change.is_some(), |this| {
                    this.cursor(CursorStyle::OperationNotAllowed)
                })
                .when_some(on_change, |this, on_change| {
                    describe(focus::track(this, &focus, cx).role(Role::Button))
                        .group(GROUP)
                        .cursor_pointer()
                        .on_click(move |_, window, cx| {
                            if index != current {
                                on_change(&index, window, cx);
                            }
                        })
                });
            steps.push(
                describe(div().id(index).role(Role::ListItem))
                    .when(!vertical, |this| this.flex_1().min_w_0())
                    .child(layout.arrange(content, marker, text)),
            );
        }

        div()
            .id(self.id)
            .role(Role::List)
            .aria_label(self.label)
            .flex()
            .when(vertical, |this| this.flex_col())
            .w_full()
            .text_token(text::BASE)
            .children(steps)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{click, draw, measure, press, size_of};

    fn stepper(vertical: bool) -> Stepper {
        Stepper::new("checkout", "Checkout")
            .steps([
                Step::new("Address").description("Home"),
                Step::new("Payment").invalid(true),
                Step::new("Review").disabled(true),
                Step::new("Done"),
            ])
            .vertical(vertical)
    }

    /// Every step the user chose, starting at the second one.
    fn open(
        cx: &mut TestAppContext,
        vertical: bool,
    ) -> (Rc<RefCell<Vec<usize>>>, &mut VisualTestContext) {
        let chosen = Rc::new(RefCell::new(vec![1]));
        let log = chosen.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            let current = *log.borrow().last().unwrap();
            div()
                .w(px(400.))
                .child(
                    stepper(vertical)
                        .current(current)
                        .on_change(move |index, window, _| {
                            log.borrow_mut().push(*index);
                            window.refresh();
                        }),
                )
        });
        (chosen, cx)
    }

    /// Everything screen readers get.
    fn announced(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    #[gpui::test]
    fn a_click_chooses_another_step_once(cx: &mut TestAppContext) {
        for vertical in [false, true] {
            let (chosen, cx) = open(cx, vertical);
            click(cx, "ruxtui-step-1");
            assert_eq!(*chosen.borrow(), [1]);
            click(cx, "ruxtui-step-3");
            click(cx, "ruxtui-step-3");
            click(cx, "ruxtui-step-0");
            assert_eq!(*chosen.borrow(), [1, 3, 0]);
        }
    }

    #[gpui::test]
    fn tab_reaches_every_step_that_can_be_chosen(cx: &mut TestAppContext) {
        let (chosen, cx) = open(cx, false);
        press(cx, "tab enter tab space tab enter");
        assert_eq!(*chosen.borrow(), [1, 0, 1, 3]);
        press(cx, "shift-tab enter");
        assert_eq!(*chosen.borrow(), [1, 0, 1, 3, 1]);
    }

    #[gpui::test]
    fn a_disabled_step_cannot_be_chosen(cx: &mut TestAppContext) {
        let (chosen, cx) = open(cx, false);
        click(cx, "ruxtui-step-2");
        assert_eq!(*chosen.borrow(), [1]);
        assert_eq!(announced(cx).matches(r#""role": "Button""#).count(), 3);
    }

    #[gpui::test]
    fn without_a_handler_it_only_shows_progress(cx: &mut TestAppContext) {
        let cx = draw(cx, || div().w(px(400.)).child(stepper(false).current(1)));
        click(cx, "ruxtui-step-0");
        press(cx, "tab enter");
        assert!(cx.update(|window, cx| window.focused(cx).is_none()));
        assert!(!announced(cx).contains(r#""role": "Button""#));
    }

    #[gpui::test]
    fn tells_screen_readers_the_position_and_state(cx: &mut TestAppContext) {
        let cx = draw(cx, || div().w(px(400.)).child(stepper(false).current(1)));
        let tree = announced(cx);
        for expected in [
            r#""role": "List""#,
            r#""label": "Checkout""#,
            r#""role": "ListItem""#,
            r#""label": "Address, done""#,
            r#""description": "Home""#,
            r#""label": "Payment, current step, has an error""#,
            r#""label": "Review, upcoming""#,
        ] {
            assert!(tree.contains(expected), "{expected} in {tree}");
        }
    }

    #[test]
    fn every_step_is_done_after_the_last() {
        let steps = (0..3).map(|index| Progress::of(index, 3));
        assert!(steps.into_iter().all(|progress| progress == Progress::Done));
    }

    #[gpui::test]
    fn steps_in_a_row_share_the_width(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, false);
        // Marker, gap, title and description.
        assert_eq!(measure(cx), (400., 32. + 8. + 20. + 20.));
        for step in ["ruxtui-step-0", "ruxtui-step-1", "ruxtui-step-3"] {
            assert_eq!(size_of(cx, step).0, 100.);
        }
    }

    #[gpui::test]
    fn steps_in_a_column_leave_room_for_the_line(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, true);
        // Text with its padding, then marker and line, then the marker alone.
        assert_eq!(size_of(cx, "ruxtui-step-0"), (400., 6. + 40. + 16.));
        assert_eq!(size_of(cx, "ruxtui-step-1"), (400., 32. + 4. + 16. + 4.));
        assert_eq!(size_of(cx, "ruxtui-step-3"), (400., 32.));
    }

    #[gpui::test]
    fn draws_every_state_in_both_themes(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, false);
        for theme in [Theme::light(), Theme::dark()] {
            cx.update(|_, cx| theme.apply(cx));
            for step in ["ruxtui-step-0", "ruxtui-step-1", "ruxtui-step-3"] {
                let center = cx.debug_bounds(step).unwrap().center();
                cx.simulate_mouse_move(center, None, Modifiers::default());
                assert_eq!(measure(cx), (400., 80.));
            }
        }
    }

    #[test]
    fn the_current_step_stands_out() {
        for theme in [Theme::light(), Theme::dark()] {
            let fill = |progress, invalid| marker_colors(progress, invalid, &theme).fill;
            assert_ne!(
                fill(Progress::Current, false),
                fill(Progress::Upcoming, false)
            );
            assert_ne!(fill(Progress::Current, true), fill(Progress::Done, true));
        }
    }
}
