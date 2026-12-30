use std::rc::Rc;

use gpui::{
    AccessibleAction, App, Bounds, CursorStyle, ElementId, Entity, FocusHandle, HitboxBehavior,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, RenderOnce, Role, SharedString, Styled, Window, canvas, div, prelude::*,
    px, relative, rems, white,
};

use super::focus;
use crate::{ActiveTheme, tokens::space};

const THUMB: f32 = 12.;
/// Steps that Page Up and Page Down move.
const PAGE: f32 = 10.;

type ChangeHandler = Rc<dyn Fn(&f32, &mut Window, &mut App)>;

/// Bar that picks a number by dragging.
///
/// It is controlled: the caller keeps the value, passes it to
/// [`value`](Self::value) and updates it in [`on_change`](Self::on_change), which
/// also runs while dragging. It fills the width of its container.
///
/// The arrows move one step, Page Up and Page Down move ten, Home and End go to the
/// limits.
///
/// ```
/// # use ruxtui::Slider;
/// Slider::new("volume", "Volume")
///     .range(0., 100.)
///     .step(5.)
///     .value(40.)
///     .on_change(|value, _window, _cx| println!("{value}"));
/// ```
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    label: SharedString,
    value: f32,
    scale: Scale,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

#[derive(Clone, Copy)]
struct Scale {
    min: f32,
    max: f32,
    step: f32,
}

impl Scale {
    /// Closest value the slider can have.
    fn snap(self, value: f32) -> f32 {
        let steps = ((value - self.min) / self.step).round();
        (self.min + steps * self.step).max(self.min).min(self.max)
    }

    fn fraction(self, value: f32) -> f32 {
        let length = self.max - self.min;
        if length > 0. {
            ((value - self.min) / length).clamp(0., 1.)
        } else {
            0.
        }
    }

    /// Value under the pointer. The center of the thumb never reaches the edges.
    fn value_at(self, x: Pixels, track: Bounds<Pixels>) -> f32 {
        let travel = track.size.width - px(THUMB);
        let fraction = (x - track.left() - px(THUMB / 2.)) / travel.max(px(1.));
        self.snap(self.min + fraction.clamp(0., 1.) * (self.max - self.min))
    }
}

impl Slider {
    /// Creates a slider from 0 to 100, in steps of 1. Screen readers announce
    /// `label`. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: 0.,
            scale: Scale {
                min: 0.,
                max: 100.,
                step: 1.,
            },
            disabled: false,
            on_change: None,
        }
    }

    /// Sets the smallest and the largest value.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.scale.min = min;
        self.scale.max = max;
        self
    }

    /// Sets the distance between two values.
    ///
    /// # Panics
    ///
    /// If `step` is not greater than 0.
    pub fn step(mut self, step: f32) -> Self {
        assert!(step > 0., "the step of a slider must be greater than 0");
        self.scale.step = step;
        self
    }

    /// Sets the current value.
    pub fn value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the new value while the user moves the slider.
    pub fn on_change(mut self, handler: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// What the event handlers need.
#[derive(Clone)]
struct Behavior {
    value: f32,
    scale: Scale,
    on_change: Option<ChangeHandler>,
}

impl Behavior {
    fn change(&self, value: f32, window: &mut Window, cx: &mut App) {
        if let Some(on_change) = &self.on_change
            && value != self.value
        {
            on_change(&value, window, cx);
        }
    }

    fn move_by(&self, steps: f32, window: &mut Window, cx: &mut App) {
        let value = self.scale.snap(self.value + steps * self.scale.step);
        self.change(value, window, cx);
    }

    fn on_key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        match keystroke.key.as_str() {
            "left" | "down" => self.move_by(-1., window, cx),
            "right" | "up" => self.move_by(1., window, cx),
            "pagedown" => self.move_by(-PAGE, window, cx),
            "pageup" => self.move_by(PAGE, window, cx),
            "home" => self.change(self.scale.min, window, cx),
            "end" => self.change(self.scale.max, window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Area that follows the pointer. It listens on the window so that a drag goes on
    /// outside the slider.
    fn pointer_area(self, dragging: Entity<bool>, focus: FocusHandle) -> impl IntoElement {
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |track, hitbox, window, _| {
                let press = (self.clone(), dragging.clone());
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    let is_press = phase.bubble() && event.button == MouseButton::Left;
                    if !is_press || !hitbox.is_hovered(window) {
                        return;
                    }
                    let (behavior, dragging) = &press;
                    set(dragging, true, cx);
                    window.focus(&focus, cx);
                    window.prevent_default();
                    let value = behavior.scale.value_at(event.position.x, track);
                    behavior.change(value, window, cx);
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
                    let value = self.scale.value_at(event.position.x, track);
                    self.change(value, window, cx);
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
}

fn set(dragging: &Entity<bool>, value: bool, cx: &mut App) {
    dragging.update(cx, |dragging, cx| {
        *dragging = value;
        cx.notify();
    });
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let dragging = window.use_keyed_state((self.id.clone(), "drag"), cx, |_, _| false);
        let highlighted =
            !self.disabled && (focus::is_visible(&focus, window) || *dragging.read(cx));
        let Scale { min, max, step } = self.scale;
        let fraction = self.scale.fraction(self.value);
        let behavior = Behavior {
            value: self.value,
            scale: self.scale,
            on_change: self.on_change,
        };
        let colors = &cx.theme().colors;

        let track = div()
            .w_full()
            .h(space::XS)
            .rounded_full()
            .overflow_hidden()
            .bg(colors.muted)
            .child(
                div()
                    .debug_selector(|| "ruxtui-slider-fill".into())
                    .h_full()
                    .w(relative(fraction))
                    .bg(colors.primary),
            );
        let thumb = div()
            .absolute()
            .left(relative(fraction))
            .size(px(THUMB))
            .rounded(px(THUMB / 2.))
            .border_1()
            .border_color(colors.ring)
            .bg(white())
            .when(highlighted, |this| {
                this.child(focus::ring(colors.ring.opacity(0.5), px(THUMB / 2.)))
            });

        div()
            .id(self.id)
            .role(Role::Slider)
            .aria_label(self.label)
            .aria_numeric_value(self.value.into())
            .aria_min_numeric_value(min.into())
            .aria_max_numeric_value(max.into())
            .aria_numeric_value_step(step.into())
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(rems(1.))
            .child(track)
            .child(
                // As wide as the path of the thumb, so that it stops at both ends.
                div()
                    .absolute()
                    .left_0()
                    .right(px(THUMB))
                    .h(px(THUMB))
                    .child(thumb),
            )
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                let keys = behavior.clone();
                let increment = behavior.clone();
                let decrement = behavior.clone();
                focus::track(this, &focus, cx)
                    .cursor_pointer()
                    .on_key_down(move |event, window, cx| keys.on_key_down(event, window, cx))
                    .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                        increment.move_by(1., window, cx);
                    })
                    .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                        decrement.move_by(-1., window, cx);
                    })
                    .child(behavior.pointer_area(dragging, focus))
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{Modifiers, Point, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::components::testing::{draw, measure, press, size_of};

    /// Opens a slider 212px wide, so that 1 is 2px of the path of the thumb.
    fn open(cx: &mut TestAppContext, disabled: bool) -> (Rc<Cell<f32>>, &mut VisualTestContext) {
        let value = Rc::new(Cell::new(50.));
        let state = value.clone();
        let cx = draw(cx, move || {
            let state = state.clone();
            div().w(px(212.)).child(
                Slider::new("volume", "Volume")
                    .step(5.)
                    .value(state.get())
                    .disabled(disabled)
                    .on_change(move |value, window, _| {
                        state.set(*value);
                        window.refresh();
                    }),
            )
        });
        (value, cx)
    }

    fn at(cx: &mut VisualTestContext, value: f32) -> Point<Pixels> {
        let bounds = cx.debug_bounds("subject").unwrap();
        point(
            bounds.left() + px(THUMB / 2. + value * 2.),
            bounds.center().y,
        )
    }

    #[gpui::test]
    fn keys_move_by_steps_and_stop_at_the_limits(cx: &mut TestAppContext) {
        let (value, cx) = open(cx, false);
        press(cx, "tab");
        for (key, expected) in [
            ("right", 55.),
            ("up", 60.),
            ("left", 55.),
            ("down", 50.),
            ("pageup", 100.),
            ("right", 100.),
            ("pagedown", 50.),
            ("home", 0.),
            ("left", 0.),
            ("end", 100.),
            ("ctrl-left", 100.),
            ("a", 100.),
        ] {
            press(cx, key);
            assert_eq!(value.get(), expected, "{key}");
        }
    }

    #[gpui::test]
    fn dragging_goes_on_outside_the_slider(cx: &mut TestAppContext) {
        let (value, cx) = open(cx, false);
        assert_eq!(measure(cx), (212., 16.));
        let start = at(cx, 21.);
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        assert_eq!(value.get(), 20.);
        let fill = size_of(cx, "ruxtui-slider-fill").0;
        assert!((fill - 212. * 0.2).abs() < 1., "{fill}");

        let below = at(cx, 80.) + point(px(0.), px(200.));
        cx.simulate_mouse_move(below, MouseButton::Left, Modifiers::default());
        assert_eq!(value.get(), 80.);
        let beyond = at(cx, 300.);
        cx.simulate_mouse_move(beyond, MouseButton::Left, Modifiers::default());
        assert_eq!(value.get(), 100.);

        cx.simulate_mouse_up(beyond, MouseButton::Left, Modifiers::default());
        let start = at(cx, 0.);
        cx.simulate_mouse_move(start, None, Modifiers::default());
        assert_eq!(value.get(), 100.);
    }

    #[gpui::test]
    fn a_release_outside_the_window_ends_the_drag(cx: &mut TestAppContext) {
        let (value, cx) = open(cx, false);
        let (start, end) = (at(cx, 20.), at(cx, 80.));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(end, None, Modifiers::default());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        assert_eq!(value.get(), 20.);
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let (value, cx) = open(cx, true);
        let start = at(cx, 20.);
        cx.simulate_click(start, Modifiers::default());
        press(cx, "tab right");
        assert_eq!(value.get(), 50.);
    }

    #[test]
    fn snaps_to_steps_counted_from_the_smallest_value() {
        let scale = Scale {
            min: 1.,
            max: 10.,
            step: 4.,
        };
        assert_eq!(
            [0., 2.9, 3.1, 9.9].map(|value| scale.snap(value)),
            [1., 1., 5., 9.]
        );
        assert_eq!(scale.fraction(5.5), 0.5);
        let empty = Scale { max: 1., ..scale };
        assert_eq!(empty.fraction(1.), 0.);
    }

    #[test]
    #[should_panic(expected = "greater than 0")]
    fn refuses_an_empty_step() {
        let _ = Slider::new("volume", "Volume").step(0.);
    }
}
