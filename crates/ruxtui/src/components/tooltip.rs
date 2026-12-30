use gpui::{
    Anchor, AnyElement, App, Bounds, ElementId, FocusHandle, IntoElement, MouseButton,
    ParentElement, Pixels, RenderOnce, Role, SharedString, Styled, Window, anchored, deferred, div,
    point, prelude::*, px, svg,
};

use super::{focus, overlay};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text},
};

const MAX_WIDTH: f32 = 320.;
const ARROW_WIDTH: f32 = 10.;
const ARROW_HEIGHT: f32 = 5.;
/// Room above the trigger for the arrow and three lines of text.
const CLEARANCE: f32 = 72.;

const ARROW_DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 5"><path d="M0 0h10L6 4.3a1.4 1.4 0 0 1-2 0z"/></svg>"#;
const ARROW_UP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 5"><path d="M0 5h10L6 .7a1.4 1.4 0 0 0-2 0z"/></svg>"#;

struct State {
    /// Only tells whether focus is inside. It is never a tab stop.
    focus: FocusHandle,
    trigger: Bounds<Pixels>,
    hovered: bool,
    dismissed: bool,
}

/// Short hint for a control, shown on hover and on keyboard focus.
///
/// Wraps the control it describes. It appears above it, or below when there is no
/// room, and Escape or a click hides it. Do not put essential information here:
/// touch users may never see it.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Button, IconName, Tooltip};
/// Tooltip::new("new-tip", "New branch")
///     .child(Button::icon_only("new", "New branch", IconName::GitBranch));
/// ```
#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    text: SharedString,
    children: Vec<AnyElement>,
}

impl Tooltip {
    /// Creates a tooltip. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for Tooltip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

fn bubble(text: SharedString, trigger: Bounds<Pixels>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let fill = theme.colors.foreground;
    let above = trigger.top() >= px(CLEARANCE);
    let center = trigger.size.width / 2.;
    let (edge, anchor, arrow, arrow_top, gap) = if above {
        (
            px(0.),
            Anchor::BottomCenter,
            ARROW_DOWN,
            -ARROW_HEIGHT,
            -ARROW_HEIGHT,
        )
    } else {
        (
            trigger.size.height,
            Anchor::TopCenter,
            ARROW_UP,
            0.,
            ARROW_HEIGHT,
        )
    };

    div()
        .absolute()
        .top(edge)
        .left(center)
        .child(
            div().absolute().top(px(arrow_top)).left_0().child(
                svg()
                    .data(arrow)
                    .absolute()
                    .left(px(-ARROW_WIDTH / 2.))
                    .w(px(ARROW_WIDTH))
                    .h(px(ARROW_HEIGHT))
                    .text_color(fill),
            ),
        )
        .child(
            anchored()
                .anchor(anchor)
                .offset(point(px(0.), px(gap)))
                .snap_to_window_with_margin(px(4.))
                .child(
                    div()
                        .id("tooltip")
                        .role(Role::Tooltip)
                        .aria_label(text.clone())
                        .debug_selector(|| "ruxtui-tooltip".into())
                        .max_w(px(MAX_WIDTH))
                        .px(space::MD)
                        .py(px(6.))
                        .rounded(theme.radius_sm())
                        .bg(fill)
                        .text_color(theme.colors.background)
                        .text_token(text::XS)
                        .child(text),
                ),
        )
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| State {
            focus: cx.focus_handle(),
            trigger: Bounds::default(),
            hovered: false,
            dismissed: false,
        });
        let focus = state.read(cx).focus.clone();
        let focused = focus::is_visible_within(&focus, window, cx);
        let (visible, trigger) = state.update(cx, |state, _| {
            let wanted = state.hovered || focused;
            state.dismissed &= wanted;
            (wanted && !state.dismissed, state.trigger)
        });

        let dismiss = {
            let state = state.clone();
            move |cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.dismissed = true;
                    cx.notify();
                });
            }
        };
        let hover = state.clone();
        div()
            .id(self.id)
            .debug_selector(|| "ruxtui-tooltip-trigger".into())
            .relative()
            .track_focus(&focus)
            .on_hover(move |hovered, _, cx| {
                hover.update(cx, |state, cx| {
                    state.hovered = *hovered;
                    cx.notify();
                });
            })
            .capture_any_mouse_down({
                let dismiss = dismiss.clone();
                move |event, _, cx| {
                    if event.button == MouseButton::Left {
                        dismiss(cx);
                    }
                }
            })
            .when(visible, |this| {
                this.on_key_down(move |event, _, cx| {
                    if event.keystroke.key == "escape" {
                        dismiss(cx);
                        cx.stop_propagation();
                    }
                })
            })
            .child(
                div()
                    .on_children_prepainted(move |children, _, cx| {
                        if let Some(bounds) = children.into_iter().reduce(|a, b| a.union(&b)) {
                            state.update(cx, |state, _| state.trigger = bounds);
                        }
                    })
                    .children(self.children),
            )
            .when(visible, |this| {
                this.child(
                    deferred(bubble(self.text, trigger, cx)).with_priority(overlay::TOOLTIP_LAYER),
                )
            })
    }
}
