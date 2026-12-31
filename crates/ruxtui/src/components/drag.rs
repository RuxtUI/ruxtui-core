//! Area that follows the pointer, for controls that pick a value by dragging, and what
//! shows under it while something moves.

use gpui::{
    App, Bounds, Context, Entity, FocusHandle, HitboxBehavior, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render,
    SharedString, Styled, Window, canvas, div, prelude::*, rems,
};

use super::{Icon, IconName, tabs};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Longest preview, in rem. A longer title is cut.
const PREVIEW_WIDTH: f32 = 12.5;

/// What follows the pointer. It is drawn outside the root of the window, so it sets
/// its own text style.
pub(super) struct DragPreview {
    pub title: SharedString,
    pub icon: Option<IconName>,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .debug_selector(|| "ruxtui-drag-preview".into())
            .flex()
            .items_center()
            .gap(rems(0.375))
            .h(ControlSize::Sm.height())
            .max_w(rems(PREVIEW_WIDTH))
            .px(space::SM)
            .rounded(tabs::tab_radius(theme))
            .border_1()
            .border_color(theme.colors.border)
            .bg(theme.colors.popover)
            .text_color(theme.colors.popover_foreground)
            .font_family(theme.font_family.clone())
            .text_token(text::BASE)
            .font_weight(weight::MEDIUM)
            .shadow_md()
            .children(self.icon.map(Icon::new))
            .child(div().min_w_0().truncate().child(self.title.clone()))
    }
}

/// Covers its positioned parent and calls `on_move` with the pointer and the bounds of the
/// area when the user presses there and while the button is down. It listens on the window
/// so that a drag goes on outside the control.
pub(super) fn area(
    dragging: Entity<bool>,
    focus: FocusHandle,
    on_move: impl Fn(Point<Pixels>, Bounds<Pixels>, &mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            let (press, pressed) = (on_move.clone(), dragging.clone());
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                let is_press = phase.bubble() && event.button == MouseButton::Left;
                if !is_press || !hitbox.is_hovered(window) {
                    return;
                }
                set(&pressed, true, cx);
                window.focus(&focus, cx);
                window.prevent_default();
                press(event.position, bounds, window, cx);
            });
            let drag = dragging.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() || !*drag.read(cx) {
                    return;
                }
                if event.pressed_button != Some(MouseButton::Left) {
                    // The button was released outside the window.
                    return set(&drag, false, cx);
                }
                on_move(event.position, bounds, window, cx);
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.bubble() && *dragging.read(cx) {
                    set(&dragging, false, cx);
                }
            });
        },
    )
    .absolute()
    .size_full()
}

fn set(dragging: &Entity<bool>, value: bool, cx: &mut App) {
    dragging.update(cx, |dragging, cx| {
        *dragging = value;
        cx.notify();
    });
}
