use std::time::Duration;

use gpui::{
    AnyElement, App, CursorStyle, Div, ElementId, Entity, IntoElement, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, RenderOnce, SharedString, StyleRefinement, Styled, Window,
    canvas, div, prelude::*, px, rems,
};

use super::{Sheet, Side, modal::CloseHandler, presence};
use crate::ActiveTheme;

/// How far down the user has to drag to close it.
const CLOSE_AFTER: f32 = 80.;
const RETURN: Duration = Duration::from_millis(200);

/// Panel that comes from the bottom of the window and that the user can drag down to
/// close.
///
/// It works like [`Sheet`]: render it always, set [`open`](Self::open), and close it in
/// [`on_close`](Self::on_close), which runs after a drag, on Escape, on the close button
/// and on a click outside. While open, Tab stays inside. Closing gives focus back to the
/// control that had it.
///
/// The user drags it by the bar at the top or by the title. A short drag brings it back.
///
/// [`Styled`] methods adjust the panel, for example `.max_w(px(480.))`.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{Button, Drawer};
/// Drawer::new("goal", "Daily goal")
///     .description("How much you want to write each day.")
///     .open(true)
///     .on_close(|_window, _cx| { /* ... */ })
///     .child("Content")
///     .action(Button::new("save", "Save"));
/// ```
#[derive(IntoElement)]
pub struct Drawer {
    sheet: Sheet,
}

impl Drawer {
    /// Creates a closed drawer. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        let mut sheet = Sheet::new(id, title).side(Side::Bottom);
        sheet.drags = true;
        Self { sheet }
    }

    /// Supporting text below the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.sheet = self.sheet.description(description);
        self
    }

    /// Sets whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.sheet = self.sheet.open(open);
        self
    }

    /// Adds a control to the footer, which is a column. Call it once for each, the main
    /// action first.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.sheet = self.sheet.action(action);
        self
    }

    /// Called when the user asks to close the drawer.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.sheet = self.sheet.on_close(handler);
        self
    }
}

impl ParentElement for Drawer {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.sheet.extend(elements);
    }
}

impl Styled for Drawer {
    fn style(&mut self) -> &mut StyleRefinement {
        self.sheet.style()
    }
}

impl RenderOnce for Drawer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.sheet
    }
}

#[derive(Default)]
struct Drag {
    /// Where the pointer was at the start.
    start: Option<Pixels>,
    distance: Pixels,
}

/// The drag of a panel that is on screen.
pub(super) struct Pull {
    state: Entity<Drag>,
    /// How far the panel is from its place.
    pub distance: Pixels,
}

impl Pull {
    /// Call it on every render. `entering` is true in the first frame.
    pub fn follow(
        id: &ElementId,
        open: bool,
        entering: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let id = ElementId::from((id.clone(), "drag"));
        let state = window.use_keyed_state(id.clone(), cx, |_, _| Drag::default());
        let (dragging, distance) = state.update(cx, |drag, _| {
            if entering {
                *drag = Drag::default();
            }
            (drag.start.is_some(), drag.distance)
        });
        // A panel that closes leaves from where the user released it.
        let target = if dragging || !open { distance } else { px(0.) };
        let jump = dragging || !open || entering;
        let distance = presence::glide(RETURN, &id, target.into(), jump, window, cx);
        Self {
            state,
            distance: px(distance),
        }
    }

    /// Part of the panel that the user drags. The caller adds what goes in it.
    pub fn grip(self, on_close: CloseHandler, cx: &App) -> Div {
        let press = self.state.clone();
        let is_dragging = self.state.read(cx).start.is_some();
        let state = self.state;
        // On the window, so that a drag goes on outside the panel.
        let follow = canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                let moved = state.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    let Some(start) = moved.read(cx).start.filter(|_| phase.bubble()) else {
                        return;
                    };
                    moved.update(cx, |drag, cx| {
                        if event.pressed_button == Some(MouseButton::Left) {
                            drag.distance = (event.position.y - start).max(px(0.));
                        } else {
                            // The button was released outside the window.
                            drag.start = None;
                        }
                        cx.notify();
                    });
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                    if !phase.bubble() || state.read(cx).start.is_none() {
                        return;
                    }
                    let distance = state.update(cx, |drag, cx| {
                        drag.start = None;
                        cx.notify();
                        drag.distance
                    });
                    if distance > px(CLOSE_AFTER) {
                        on_close(window, cx);
                    }
                });
            },
        );
        div()
            .flex()
            .flex_none()
            .flex_col()
            .debug_selector(|| "ruxtui-drawer-grip".into())
            .cursor(if is_dragging {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                window.prevent_default();
                press.update(cx, |drag, _| {
                    *drag = Drag {
                        start: Some(event.position.y),
                        distance: px(0.),
                    }
                });
            })
            .child(follow.absolute())
            .child(
                div()
                    .mx_auto()
                    .mt(rems(1.))
                    .w(rems(6.25))
                    .h(rems(0.25))
                    .rounded_full()
                    .bg(cx.theme().colors.input),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Bounds, Modifiers, TestAppContext, VisualTestContext, point, size};

    use super::*;
    use crate::{
        Button,
        components::testing::{draw, press, wait},
    };

    const PANEL: &str = "ruxtui-sheet";
    const GRIP: &str = "ruxtui-drawer-grip";

    fn show(cx: &mut TestAppContext) -> (Rc<Cell<bool>>, &mut VisualTestContext) {
        let open = Rc::new(Cell::new(true));
        let state = open.clone();
        let cx = draw(cx, move || {
            let state = state.clone();
            Drawer::new("drawer", "Goal")
                .description("For each day.")
                .open(state.get())
                .on_close(move |window, _| {
                    state.set(false);
                    window.refresh();
                })
                .child(div().h(px(100.)))
                .action(Button::new("save", "Save"))
        });
        cx.simulate_resize(size(px(1000.), px(600.)));
        settle(cx);
        (open, cx)
    }

    /// Lets the animations end.
    fn settle(cx: &mut VisualTestContext) {
        wait(cx, 400);
        wait(cx, 1);
    }

    fn panel(cx: &mut VisualTestContext) -> Bounds<Pixels> {
        cx.debug_bounds(PANEL).expect("open")
    }

    fn drag(cx: &mut VisualTestContext, distance: f32) {
        let start = cx.debug_bounds(GRIP).unwrap().center();
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        let end = start + point(px(0.), px(distance));
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    }

    fn release(cx: &mut VisualTestContext) {
        cx.simulate_mouse_up(
            point(px(500.), px(500.)),
            MouseButton::Left,
            Modifiers::default(),
        );
    }

    #[gpui::test]
    fn sits_in_the_middle_of_the_bottom(cx: &mut TestAppContext) {
        let (_, cx) = show(cx);
        let panel = panel(cx);
        assert_eq!(panel.bottom(), px(600.));
        assert_eq!((panel.left(), panel.right()), (px(180.), px(820.)));
    }

    #[gpui::test]
    fn a_long_drag_closes_it(cx: &mut TestAppContext) {
        let (open, cx) = show(cx);
        let top = panel(cx).top();
        drag(cx, 90.);
        assert_eq!(panel(cx).top(), top + px(90.));
        assert!(open.get(), "it waits for the button to be released");
        release(cx);
        assert!(!open.get());
        settle(cx);
        assert!(cx.debug_bounds(PANEL).is_none());

        open.set(true);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        settle(cx);
        assert_eq!(panel(cx).top(), top, "it opens in its place again");
    }

    #[gpui::test]
    fn a_short_drag_brings_it_back(cx: &mut TestAppContext) {
        let (open, cx) = show(cx);
        let top = panel(cx).top();
        drag(cx, 60.);
        assert_eq!(panel(cx).top(), top + px(60.));
        release(cx);
        settle(cx);
        assert!(open.get());
        assert_eq!(panel(cx).top(), top);
        drag(cx, -60.);
        assert_eq!(panel(cx).top(), top, "it does not go up");
    }

    #[gpui::test]
    fn a_release_outside_the_window_ends_the_drag(cx: &mut TestAppContext) {
        let (open, cx) = show(cx);
        let top = panel(cx).top();
        drag(cx, 200.);
        cx.simulate_mouse_move(point(px(500.), px(400.)), None, Modifiers::default());
        settle(cx);
        assert!(open.get());
        assert_eq!(panel(cx).top(), top);
    }

    #[gpui::test]
    fn escape_closes_it(cx: &mut TestAppContext) {
        let (open, cx) = show(cx);
        press(cx, "escape");
        assert!(!open.get());
    }
}
