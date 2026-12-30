//! Area that follows the pointer, for controls that pick a value by dragging.

use gpui::{
    App, Bounds, Entity, FocusHandle, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Styled, Window, canvas,
};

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
