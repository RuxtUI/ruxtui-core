use gpui::{
    AnyElement, App, Bounds, ElementId, FocusHandle, IntoElement, MouseButton, ParentElement,
    Pixels, RenderOnce, Role, SharedString, Styled, Window, deferred, div, prelude::*, px, svg,
};

use super::{
    focus,
    overlay::{self, Align, Placement, Side},
};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text},
};

const MAX_WIDTH: f32 = 320.;
const ARROW_WIDTH: f32 = 10.;
const ARROW_HEIGHT: f32 = 5.;
/// Room above the trigger for the arrow and three lines of text.
const CLEARANCE: f32 = 72.;
const WINDOW_MARGIN: f32 = 4.;

const ARROW_DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 5"><path d="M0 0h10L6 4.3a1.4 1.4 0 0 1-2 0z"/></svg>"#;
const ARROW_UP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 5"><path d="M0 5h10L6 .7a1.4 1.4 0 0 0-2 0z"/></svg>"#;

const ARROW_LEFT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 5 10"><path d="M5 0v10L.7 6a1.4 1.4 0 0 1 0-2z"/></svg>"#;
const ARROW_RIGHT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 5 10"><path d="M0 0v10l4.3-4a1.4 1.4 0 0 0 0-2z"/></svg>"#;

struct State {
    /// Only tells whether focus is inside. It is never a tab stop.
    focus: FocusHandle,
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
    side: Option<Side>,
    children: Vec<AnyElement>,
}

impl Tooltip {
    /// Creates a tooltip. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            side: None,
            children: Vec::new(),
        }
    }

    /// Sets the side where it appears, for a control whose neighbors are above and below.
    pub(super) fn side(mut self, side: Side) -> Self {
        self.side = Some(side);
        self
    }
}

impl ParentElement for Tooltip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

fn arrow(side: Side, trigger: Bounds<Pixels>, cx: &App) -> impl IntoElement {
    let middle = |length: Pixels| length / 2. - px(ARROW_WIDTH / 2.);
    let (width, height) = (trigger.size.width, trigger.size.height);
    let (shape, left, top) = match side {
        Side::Top => (ARROW_DOWN, middle(width), px(-ARROW_HEIGHT)),
        Side::Bottom => (ARROW_UP, middle(width), height),
        Side::Left => (ARROW_RIGHT, px(-ARROW_HEIGHT), middle(height)),
        Side::Right => (ARROW_LEFT, width, middle(height)),
    };
    let (arrow_width, arrow_height) = match side {
        Side::Top | Side::Bottom => (ARROW_WIDTH, ARROW_HEIGHT),
        Side::Left | Side::Right => (ARROW_HEIGHT, ARROW_WIDTH),
    };
    svg()
        .data(shape)
        .absolute()
        .top(top)
        .left(left)
        .w(px(arrow_width))
        .h(px(arrow_height))
        .text_color(cx.theme().colors.foreground)
}

fn bubble(text: SharedString, side: Side, trigger: Bounds<Pixels>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let content = div()
        .id("tooltip")
        .role(Role::Tooltip)
        .aria_label(text.clone())
        .debug_selector(|| "ruxtui-tooltip".into())
        .max_w(px(MAX_WIDTH))
        .px(space::MD)
        .py(px(6.))
        .rounded(theme.radius_sm())
        .bg(theme.colors.foreground)
        .text_color(theme.colors.background)
        .text_token(text::XS)
        .child(text);
    let placement = Placement {
        gap: px(ARROW_HEIGHT),
        margin: px(WINDOW_MARGIN),
        ..Placement::new(side, Align::Center)
    };
    overlay::attach(trigger, placement, overlay::TOOLTIP_LAYER, content)
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| State {
            focus: cx.focus_handle(),
            hovered: false,
            dismissed: false,
        });
        let focus = state.read(cx).focus.clone();
        let focused = focus::is_visible_within(&focus, window, cx);
        let visible = state.update(cx, |state, _| {
            let wanted = state.hovered || focused;
            state.dismissed &= wanted;
            wanted && !state.dismissed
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
        let (wrapper, trigger) = overlay::trigger(&self.id, self.children, window, cx);
        wrapper
            .id(self.id)
            .debug_selector(|| "ruxtui-tooltip-trigger".into())
            .track_focus(&focus)
            .on_hover(move |hovered, _, cx| {
                state.update(cx, |state, cx| {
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
            .when(visible, |this| {
                let above_or_below = if trigger.top() >= px(CLEARANCE) {
                    Side::Top
                } else {
                    Side::Bottom
                };
                let side = self.side.unwrap_or(above_or_below);
                let arrow = div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .child(arrow(side, trigger, cx));
                this.child(deferred(arrow).with_priority(overlay::TOOLTIP_LAYER))
                    .child(bubble(self.text, side, trigger, cx))
            })
    }
}
