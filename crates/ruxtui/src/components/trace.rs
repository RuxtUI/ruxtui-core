use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled,
    Window, div, prelude::*, px, rems,
};

use super::{Icon, IconName, Shimmer, focus, spinner};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text},
};

/// How a [`TraceStep`] goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TraceStatus {
    /// It ended well.
    #[default]
    Done,
    /// It goes on now.
    Running,
    /// It waits for its turn.
    Pending,
    /// It went wrong. Say why in the description or in the content.
    Failed,
}

type ChangeHandler = Box<dyn Fn(&bool, &mut Window, &mut App)>;

/// Step of a [`Trace`]. With children, it opens and closes to show them.
///
/// It is controlled: the caller keeps the value, passes it to [`open`](Self::open) and
/// updates it in [`on_change`](Self::on_change).
#[derive(IntoElement)]
pub struct TraceStep {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<IconName>,
    status: TraceStatus,
    open: bool,
    on_change: Option<ChangeHandler>,
    children: Vec<AnyElement>,
}

impl TraceStep {
    /// Creates a step that ended well. The `id` must be unique in the trace.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            icon: None,
            status: TraceStatus::default(),
            open: false,
            on_change: None,
            children: Vec::new(),
        }
    }

    /// Adds quiet text after the title, such as how long it took.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Changes the icon. Without it, the icon comes from the status.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets how it goes.
    pub fn status(mut self, status: TraceStatus) -> Self {
        self.status = status;
        self
    }

    /// Sets whether the content shows.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with the new value when the user opens or closes it.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }
}

impl ParentElement for TraceStep {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for TraceStep {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let focus_visible = focus::is_visible(&focus, window);
        let theme = cx.theme();
        let colors = &theme.colors;
        let failed = self.status == TraceStatus::Failed;
        let running = self.status == TraceStatus::Running;
        let color = if failed {
            colors.destructive
        } else {
            colors.muted_foreground
        };
        let hover = if failed { color } else { colors.foreground };
        let icon = match (self.icon, self.status) {
            (None, TraceStatus::Running) => {
                spinner::indicator(rems(1.), colors.muted_foreground).into_any_element()
            }
            (icon, status) => Icon::new(icon.unwrap_or(match status {
                TraceStatus::Failed => IconName::CircleExclamationPoint,
                TraceStatus::Pending => IconName::CircleDashed,
                TraceStatus::Done | TraceStatus::Running => IconName::CircleCheck,
            }))
            .into_any_element(),
        };
        let expands = !self.children.is_empty();
        let next = !self.open;

        let line = div()
            .id("line")
            .debug_selector(|| "ruxtui-trace-line".into())
            .aria_label(self.title.clone())
            .when_some(self.description.clone(), |this, text| {
                this.aria_description(text)
            })
            .relative()
            .flex()
            .items_center()
            .gap(space::SM)
            .max_w_full()
            .rounded(theme.radius)
            .text_color(color)
            .when(self.status == TraceStatus::Pending, |this| {
                this.opacity(0.6)
            })
            .child(div().flex_none().child(icon))
            .child(div().min_w_0().truncate().map(|this| {
                if running {
                    this.child(Shimmer::new("title", self.title))
                } else {
                    this.child(self.title)
                }
            }))
            .children(self.description.map(|text| {
                div()
                    .flex_none()
                    .text_color(colors.muted_foreground)
                    .child(text)
            }));
        let line = match self.on_change.filter(|_| expands) {
            Some(on_change) => focus::track(line, &focus, cx)
                .role(Role::Button)
                .aria_expanded(self.open)
                .cursor_pointer()
                .hover(move |style| style.text_color(hover))
                .when(focus_visible, |this| {
                    this.child(focus::ring(colors.ring.opacity(0.5), theme.radius))
                })
                .child(Icon::new(if self.open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                }))
                .on_click(move |_, window, cx| on_change(&next, window, cx)),
            None => line.role(Role::Label),
        };

        div()
            .id(self.id)
            .role(Role::ListItem)
            .flex()
            .flex_col()
            .items_start()
            .child(line)
            .when(expands && self.open, |this| {
                this.child(
                    div()
                        .w_full()
                        .mt(space::SM)
                        .mb(space::XS)
                        // The line comes down from the middle of the icon.
                        .pl(px(7.))
                        .child(
                            div()
                                .pl(space::LG)
                                .border_l_1()
                                .border_color(colors.border)
                                .text_color(colors.muted_foreground)
                                .children(self.children),
                        ),
                )
            })
    }
}

/// What a longer work did, step by step, such as the answer of an assistant, a build or
/// an import.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Trace, TraceStatus, TraceStep};
/// Trace::new("build", "Build")
///     .step(
///         TraceStep::new("fetch", "Fetched the packages")
///             .description("3 s")
///             .open(true)
///             .on_change(|open, _window, _cx| println!("{open}"))
///             .child("42 packages"),
///     )
///     .step(TraceStep::new("compile", "Compiling").status(TraceStatus::Running));
/// ```
#[derive(IntoElement)]
pub struct Trace {
    id: ElementId,
    label: SharedString,
    steps: Vec<TraceStep>,
}

impl Trace {
    /// Creates an empty trace. `label` is the name announced by screen readers. The `id`
    /// must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            steps: Vec::new(),
        }
    }

    /// Adds a step.
    pub fn step(mut self, step: TraceStep) -> Self {
        self.steps.push(step);
        self
    }

    /// Adds several steps.
    pub fn steps(mut self, steps: impl IntoIterator<Item = TraceStep>) -> Self {
        self.steps.extend(steps);
        self
    }
}

impl RenderOnce for Trace {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            .role(Role::List)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .gap(space::SM)
            .w_full()
            .text_token(text::BASE)
            .children(self.steps)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{click, draw, measure, press};

    #[gpui::test]
    fn a_step_opens_and_closes(cx: &mut TestAppContext) {
        let open = Rc::new(Cell::new(false));
        let state = open.clone();
        let cx = draw(cx, move || {
            let state = state.clone();
            Trace::new("trace", "Trace").step(
                TraceStep::new("read", "Read the files")
                    .description("3 files")
                    .open(state.get())
                    .on_change(move |open, window, _| {
                        state.set(*open);
                        window.refresh();
                    })
                    .child(div().h(px(50.))),
            )
        });
        assert_eq!(measure(cx).1, 20.);
        click(cx, "ruxtui-trace-line");
        assert!(open.get());
        assert_eq!(measure(cx).1, 20. + 8. + 50. + 4.);
        press(cx, "enter");
        assert!(!open.get());
    }

    #[gpui::test]
    fn every_status_has_the_same_height(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            Trace::new("trace", "Trace")
                .steps(
                    [
                        TraceStatus::Done,
                        TraceStatus::Running,
                        TraceStatus::Pending,
                        TraceStatus::Failed,
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(index, status)| TraceStep::new(index, "Step").status(status)),
                )
                .step(TraceStep::new("search", "Searched").icon(IconName::Search))
        });
        assert_eq!(measure(cx).1, 5. * 20. + 4. * 8.);
    }

    #[gpui::test]
    fn a_step_without_content_does_not_take_focus(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            Trace::new("trace", "Trace")
                .step(TraceStep::new("read", "Read").on_change(|_, _, _| panic!("nothing opens")))
        });
        click(cx, "ruxtui-trace-line");
        press(cx, "tab enter");
        assert!(cx.update(|window, cx| window.focused(cx).is_none()));
    }
}
