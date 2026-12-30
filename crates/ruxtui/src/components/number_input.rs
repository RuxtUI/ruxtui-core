use std::{rc::Rc, time::Duration};

use gpui::{
    App, Context, CursorStyle, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render, Role, SharedString, Styled,
    Subscription, Task, Window, div, prelude::*, px, rems,
};

use super::{Icon, IconName, Input, InputChange, input::Spin, text_editor::TextEditor as _};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, space},
};

/// Steps that Page Up and Page Down move.
const PAGE: f64 = 10.;
/// Side of a button, in rem.
const BUTTON: f32 = 1.5;
const BUTTON_GAP: f32 = 0.125;
/// How long a button is held before it repeats.
const REPEAT_DELAY: Duration = Duration::from_millis(400);
const REPEAT_INTERVAL: Duration = Duration::from_millis(60);

/// Events emitted by a [`NumberInput`]. Listen with `cx.subscribe`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumberInputChange {
    /// The user changed the number. Carries the new value.
    Change(f64),
    /// Enter was pressed. A new value is reported first.
    Submit,
}

/// Field for a number, with buttons that lower and raise it.
///
/// Like [`Input`], it holds state, so it is a view: create it once with `cx.new` and
/// keep the [`Entity`].
///
/// Typing is free. The text becomes the value when the field loses focus or on Enter:
/// a number outside the range moves to the closest limit, and text that is not a
/// number goes back to the last value. The decimal separator is a point.
///
/// Up and Down move one step, Page Up and Page Down move ten.
///
/// ```
/// # use gpui::{App, AppContext, Entity};
/// # use ruxtui::NumberInput;
/// # fn example(cx: &mut App) -> Entity<NumberInput> {
/// cx.new(|cx| {
///     NumberInput::new("Quantity", cx)
///         .range(1., 99.)
///         .default_value(1.)
/// })
/// # }
/// ```
pub struct NumberInput {
    input: Entity<Input>,
    label: SharedString,
    value: f64,
    scale: Scale,
    size: ControlSize,
    disabled: bool,
    invalid: bool,
    /// The text was typed and has not become the value yet.
    edited: bool,
    hold: Option<Task<()>>,
    blur: Option<Subscription>,
    _input_changes: Subscription,
}

#[derive(Clone, Copy)]
struct Scale {
    min: f64,
    max: f64,
    step: f64,
}

impl Scale {
    fn clamp(self, value: f64) -> f64 {
        value.max(self.min).min(self.max)
    }

    /// Rounds to the decimals of both numbers, so that 0.1 + 0.2 is 0.3.
    fn step_from(self, value: f64, steps: f64) -> f64 {
        let decimals = decimals(value).max(decimals(self.step));
        let sum = value + steps * self.step;
        self.clamp(format!("{sum:.decimals$}").parse().unwrap_or(sum))
    }
}

fn decimals(value: f64) -> usize {
    value
        .to_string()
        .split_once('.')
        .map_or(0, |(_, decimals)| decimals.len())
}

fn format(value: f64) -> String {
    // Adding 0 turns -0 into 0.
    (value + 0.).to_string()
}

fn parse(text: &str) -> Option<f64> {
    text.trim()
        .parse()
        .ok()
        .filter(|value: &f64| value.is_finite())
}

impl EventEmitter<NumberInputChange> for NumberInput {}

impl NumberInput {
    /// Creates a field with the value 0, in steps of 1 and without limits. `label` is
    /// the name announced by screen readers; showing a visible label is up to the
    /// caller.
    pub fn new(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let label = label.into();
        let input = cx.new(|cx| Input::new(label.clone(), cx));
        let input_changes = cx.subscribe(&input, |this, _, event, cx| match event {
            InputChange::Change(_) => {
                this.edited = true;
                cx.notify();
            }
            InputChange::Submit => {
                this.commit(cx);
                cx.emit(NumberInputChange::Submit);
            }
        });
        Self {
            input,
            label,
            value: 0.,
            scale: Scale {
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
                step: 1.,
            },
            size: ControlSize::default(),
            disabled: false,
            invalid: false,
            edited: false,
            hold: None,
            blur: None,
            _input_changes: input_changes,
        }
    }

    /// Sets the smallest and the largest value. For a single limit, pass
    /// `f64::INFINITY` or `f64::NEG_INFINITY` as the other one.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.scale.min = min;
        self.scale.max = max;
        self.value = self.scale.clamp(self.value);
        self
    }

    /// Sets how much a button or an arrow key changes the value. Typed numbers do not
    /// have to match a step.
    ///
    /// # Panics
    ///
    /// If `step` is not greater than 0.
    pub fn step(mut self, step: f64) -> Self {
        assert!(
            step > 0.,
            "the step of a number input must be greater than 0"
        );
        self.scale.step = step;
        self
    }

    /// Sets the initial value.
    pub fn default_value(mut self, value: f64) -> Self {
        self.replace_value(value);
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// When disabled, it takes neither focus nor edits.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the value as invalid.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Current value. While the user types, it is the value from before.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// Replaces the value from code. Does not emit [`NumberInputChange::Change`].
    /// The range applies, and a value that is not finite is ignored.
    pub fn set_value(&mut self, value: f64, cx: &mut Context<Self>) {
        self.replace_value(value);
        cx.notify();
    }

    /// Enables or disables an existing field.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        self.hold = None;
        cx.notify();
    }

    /// Marks an existing field as invalid or valid.
    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        self.invalid = invalid;
        cx.notify();
    }

    fn replace_value(&mut self, value: f64) {
        if value.is_finite() {
            self.value = self.scale.clamp(value);
            self.edited = false;
        }
    }

    /// The value that the text stands for.
    fn current(&self, cx: &App) -> f64 {
        let typed = self
            .edited
            .then(|| parse(self.input.read(cx).value()))
            .flatten();
        typed.map_or(self.value, |typed| self.scale.clamp(typed))
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        self.change(self.current(cx), cx);
    }

    fn change(&mut self, value: f64, cx: &mut Context<Self>) {
        let changed = value != self.value;
        self.replace_value(value);
        if changed {
            cx.emit(NumberInputChange::Change(self.value));
        }
        cx.notify();
    }

    /// Returns whether the value moved.
    fn move_by(&mut self, steps: f64, cx: &mut Context<Self>) -> bool {
        let current = self.current(cx);
        let next = self.scale.step_from(current, steps);
        self.change(next, cx);
        next != current
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        let steps = match keystroke.key.as_str() {
            "up" => 1.,
            "down" => -1.,
            "pageup" => PAGE,
            "pagedown" => -PAGE,
            _ => return,
        };
        self.move_by(steps, cx);
        cx.stop_propagation();
    }

    /// Moves once, then keeps moving until the button is released.
    fn press(&mut self, steps: f64, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle(cx), cx);
        // Otherwise a focusable parent, such as a dialog, takes the focus.
        window.prevent_default();
        self.move_by(steps, cx);
        self.hold = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REPEAT_DELAY).await;
            while let Ok(true) = this.update(cx, |this, cx| this.move_by(steps, cx)) {
                cx.background_executor().timer(REPEAT_INTERVAL).await;
            }
        }));
    }

    fn button(
        &self,
        direction: Direction,
        at_limit: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let hover = if theme.is_dark() {
            colors.muted.opacity(0.5)
        } else {
            colors.muted
        };
        let foreground = colors.foreground;
        let (id, verb, icon, steps) = match direction {
            Direction::Down => ("ruxtui-number-down", "Decrease", IconName::Minus, -1.),
            Direction::Up => ("ruxtui-number-up", "Increase", IconName::Plus, 1.),
        };

        div()
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::Button)
            .aria_label(format!("{verb} {}", self.label))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(rems(BUTTON))
            .rounded((theme.radius - px(3.)).max(px(0.)))
            .text_color(colors.muted_foreground)
            // Over the field, which must not take the press as its own.
            .occlude()
            .child(Icon::new(icon))
            .map(|this| {
                if at_limit || self.disabled {
                    this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed)
                } else {
                    this.cursor_pointer()
                        .hover(|style| style.bg(hover).text_color(foreground))
                        .active(|style| style.top(px(1.)))
                }
            })
            .when(!self.disabled, |this| {
                let release = |this: &mut Self| this.hold = None;
                this.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        this.press(steps, window, cx);
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, _| release(this)),
                )
                .on_hover(cx.listener(move |this, hovered: &bool, _, _| {
                    if !hovered {
                        release(this);
                    }
                }))
            })
    }

    /// Hands the state to the field before it renders. It does not notify: that would
    /// ask for a new frame on every frame.
    fn update_input(&self, value: f64, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let on_step = Rc::new(move |steps, _: &mut Window, cx: &mut App| {
            // Only fails if the field has just been dropped.
            let _ = this.update(cx, |this, cx| this.move_by(steps, cx));
        });
        let text = (!self.edited).then(|| format(self.value));
        self.input.update(cx, |input, _| {
            input.size = self.size;
            input.disabled = self.disabled;
            input.invalid = self.invalid;
            input.spin = Some(Spin {
                value,
                min: self.scale.min,
                max: self.scale.max,
                step: self.scale.step,
                on_step,
                trailing: rems(2. * BUTTON + BUTTON_GAP + 2. * space::XS.0),
            });
            if let Some(text) = text
                && input.value().as_ref() != text
            {
                input.replace_value(&text);
            }
        });
    }
}

#[derive(Clone, Copy)]
enum Direction {
    Down,
    Up,
}

impl Focusable for NumberInput {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for NumberInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.blur.is_none() {
            let focus = self.focus_handle(cx);
            self.blur = Some(cx.on_blur(&focus, window, |this, window, cx| {
                this.hold = None;
                // GPUI ignores `notify` until the focus listeners have run.
                cx.defer_in(window, |this, _, cx| this.commit(cx));
            }));
        }
        let value = self.current(cx);
        self.update_input(value, cx);

        div()
            .relative()
            .w_full()
            .when(!self.disabled, |this| {
                this.on_key_down(cx.listener(Self::on_key_down))
            })
            .child(self.input.clone())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(space::XS)
                    .flex()
                    .items_center()
                    .gap(rems(BUTTON_GAP))
                    .child(self.button(Direction::Down, value <= self.scale.min, cx))
                    .child(self.button(Direction::Up, value >= self.scale.max, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        Theme,
        components::testing::{click, draw, measure, size_of},
    };

    const DOWN: &str = "ruxtui-number-down";
    const UP: &str = "ruxtui-number-up";

    type Events = Rc<RefCell<Vec<NumberInputChange>>>;

    fn open(
        cx: &mut TestAppContext,
        configure: impl FnOnce(NumberInput) -> NumberInput,
    ) -> (Entity<NumberInput>, Events, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let field = cx.new(|cx| configure(NumberInput::new("Quantity", cx)));
        let events = Events::default();
        let log = events.clone();
        cx.update(|cx| {
            cx.subscribe(&field, move |_, event, _| log.borrow_mut().push(*event))
                .detach();
        });
        let content = field.clone();
        let cx = draw(cx, move || div().w(px(200.)).child(content.clone()));
        (field, events, cx)
    }

    fn state(field: &Entity<NumberInput>, cx: &mut VisualTestContext) -> (f64, String) {
        field.read_with(cx, |field, cx| {
            (field.value(), field.input.read(cx).value().to_string())
        })
    }

    fn is_focused(field: &Entity<NumberInput>, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| field.focus_handle(cx).is_focused(window))
    }

    /// Focuses the field and replaces its text.
    fn retype(field: &Entity<NumberInput>, text: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.focus(&field.focus_handle(cx), cx));
        cx.simulate_keystrokes("home shift-end");
        cx.simulate_input(text);
    }

    fn advance(cx: &mut VisualTestContext, time: Duration) {
        cx.executor().advance_clock(time);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn keys_move_by_steps_and_stop_at_the_limits(cx: &mut TestAppContext) {
        let (field, events, cx) = open(cx, |field| field.range(0., 30.).default_value(5.));
        cx.simulate_keystrokes("tab");
        for (key, expected) in [
            ("up", 6.),
            ("down", 5.),
            ("pageup", 15.),
            ("shift-up", 15.),
            ("pageup", 25.),
            ("pageup", 30.),
            ("up", 30.),
            ("pagedown", 20.),
        ] {
            cx.simulate_keystrokes(key);
            assert_eq!(state(&field, cx), (expected, expected.to_string()), "{key}");
        }
        assert_eq!(events.borrow().len(), 6);
        assert_eq!(events.borrow()[0], NumberInputChange::Change(6.));
    }

    #[gpui::test]
    fn home_and_end_move_the_caret(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field.default_value(5.));
        cx.simulate_keystrokes("tab home");
        cx.simulate_input("1");
        cx.simulate_keystrokes("end");
        cx.simulate_input("2");
        assert_eq!(state(&field, cx), (5., "152".into()));
    }

    #[gpui::test]
    fn typed_text_becomes_the_value_on_enter(cx: &mut TestAppContext) {
        use NumberInputChange::{Change, Submit};
        let (field, events, cx) = open(cx, |field| field.range(0., 100.).default_value(5.));
        for (text, value, expected) in [
            ("42", 42., vec![Change(42.), Submit]),
            ("042", 42., vec![Submit]),
            ("7.25", 7.25, vec![Change(7.25), Submit]),
            ("250", 100., vec![Change(100.), Submit]),
            ("-3", 0., vec![Change(0.), Submit]),
            ("-0", 0., vec![Submit]),
            ("many", 0., vec![Submit]),
            ("inf", 0., vec![Submit]),
            ("NaN", 0., vec![Submit]),
            (" ", 0., vec![Submit]),
        ] {
            retype(&field, text, cx);
            assert_eq!(state(&field, cx).1, text);
            assert!(events.borrow().is_empty(), "{text}");
            cx.simulate_keystrokes("enter");
            assert_eq!(state(&field, cx), (value, value.to_string()), "{text}");
            assert_eq!(events.take(), expected, "{text}");
        }
    }

    #[gpui::test]
    fn typed_text_becomes_the_value_when_focus_leaves(cx: &mut TestAppContext) {
        let (field, events, cx) = open(cx, |field| field.range(0., 100.));
        retype(&field, "250", cx);
        cx.update(|window, cx| window.blur(cx));
        cx.run_until_parked();
        assert_eq!(state(&field, cx), (100., "100".into()));
        assert_eq!(events.take(), [NumberInputChange::Change(100.)]);

        retype(&field, "", cx);
        cx.simulate_keystrokes("backspace");
        assert_eq!(state(&field, cx).1, "");
        cx.update(|window, cx| window.blur(cx));
        cx.run_until_parked();
        assert_eq!(state(&field, cx), (100., "100".into()));
        assert!(events.borrow().is_empty());
    }

    #[gpui::test]
    fn steps_start_from_the_typed_number(cx: &mut TestAppContext) {
        let (field, events, cx) = open(cx, |field| field);
        retype(&field, "20", cx);
        cx.simulate_keystrokes("up");
        assert_eq!(state(&field, cx), (21., "21".into()));
        assert_eq!(events.take(), [NumberInputChange::Change(21.)]);
    }

    #[gpui::test]
    fn decimal_steps_stay_exact(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field.step(0.1));
        cx.simulate_keystrokes("tab up up up");
        assert_eq!(state(&field, cx), (0.3, "0.3".into()));
        cx.simulate_keystrokes("down down down down");
        assert_eq!(state(&field, cx), (-0.1, "-0.1".into()));
        cx.simulate_keystrokes("up");
        assert_eq!(state(&field, cx).1, "0");
        retype(&field, "0.25", cx);
        cx.simulate_keystrokes("up");
        assert_eq!(state(&field, cx).1, "0.35");
    }

    #[gpui::test]
    fn buttons_step_and_keep_the_focus_in_the_field(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field.range(0., 2.));
        for (button, expected) in [
            (UP, 1.),
            (UP, 2.),
            (UP, 2.),
            (DOWN, 1.),
            (DOWN, 0.),
            (DOWN, 0.),
        ] {
            click(cx, button);
            assert_eq!(state(&field, cx).0, expected);
            assert!(is_focused(&field, cx));
        }
    }

    #[gpui::test]
    fn the_field_is_a_single_tab_stop(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field);
        cx.simulate_keystrokes("tab");
        assert!(is_focused(&field, cx));
        cx.simulate_keystrokes("tab");
        assert!(is_focused(&field, cx));
    }

    #[gpui::test]
    fn a_held_button_repeats_until_it_is_released(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field);
        let up = cx.debug_bounds(UP).unwrap().center();
        cx.simulate_mouse_down(up, MouseButton::Left, Modifiers::default());
        assert_eq!(state(&field, cx).0, 1.);
        advance(cx, REPEAT_DELAY);
        assert_eq!(state(&field, cx).0, 2.);
        advance(cx, REPEAT_INTERVAL);
        advance(cx, REPEAT_INTERVAL);
        assert_eq!(state(&field, cx).0, 4.);
        cx.simulate_mouse_up(up, MouseButton::Left, Modifiers::default());
        advance(cx, REPEAT_DELAY);
        assert_eq!(state(&field, cx).0, 4.);
    }

    #[gpui::test]
    fn a_held_button_stops_when_the_pointer_or_the_focus_leaves(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field);
        let up = cx.debug_bounds(UP).unwrap().center();
        cx.simulate_mouse_move(up, None, Modifiers::default());
        cx.simulate_mouse_down(up, MouseButton::Left, Modifiers::default());
        let outside = up + point(px(0.), px(100.));
        cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::default());
        advance(cx, REPEAT_DELAY);
        assert_eq!(state(&field, cx).0, 1.);

        cx.simulate_mouse_down(up, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.blur(cx));
        advance(cx, REPEAT_DELAY);
        assert_eq!(state(&field, cx).0, 2.);
    }

    #[gpui::test]
    fn a_held_button_stops_at_the_limit(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field.range(0., 2.));
        let up = cx.debug_bounds(UP).unwrap().center();
        cx.simulate_mouse_down(up, MouseButton::Left, Modifiers::default());
        for _ in 0..4 {
            advance(cx, REPEAT_DELAY);
        }
        assert_eq!(state(&field, cx).0, 2.);
        field.update(cx, |field, cx| field.set_value(0., cx));
        advance(cx, REPEAT_DELAY);
        assert_eq!(state(&field, cx).0, 0.);
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let (field, events, cx) = open(cx, |field| field.disabled(true).default_value(3.));
        click(cx, UP);
        cx.simulate_keystrokes("tab up");
        assert!(!is_focused(&field, cx));
        assert_eq!(state(&field, cx), (3., "3".into()));

        field.update(cx, |field, cx| field.set_disabled(false, cx));
        cx.run_until_parked();
        click(cx, UP);
        assert_eq!(state(&field, cx).0, 4.);
        assert_eq!(events.borrow().len(), 1);
    }

    #[gpui::test]
    fn code_changes_the_value_without_an_event(cx: &mut TestAppContext) {
        let (field, events, cx) = open(cx, |field| field.range(0., 10.));
        retype(&field, "7", cx);
        for (value, expected) in [(4., 4.), (50., 10.), (f64::NAN, 10.)] {
            field.update(cx, |field, cx| field.set_value(value, cx));
            cx.run_until_parked();
            assert_eq!(state(&field, cx), (expected, expected.to_string()));
        }
        assert!(events.borrow().is_empty());
    }

    #[gpui::test]
    fn is_as_tall_as_an_input(cx: &mut TestAppContext) {
        for size in [ControlSize::Sm, ControlSize::Md, ControlSize::Lg] {
            let (_, _, cx) = open(cx, |field| field.size(size));
            assert_eq!(measure(cx), (200., size.height().0 * 16.));
            assert_eq!(size_of(cx, UP), (24., 24.));
        }
    }

    #[gpui::test]
    fn draws_in_the_dark_theme_and_as_invalid(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field.invalid(true));
        cx.update(|_, cx| Theme::dark().apply(cx));
        cx.run_until_parked();
        assert!(field.read_with(cx, |field, cx| field.input.read(cx).invalid));
        field.update(cx, |field, cx| field.set_invalid(false, cx));
        cx.run_until_parked();
        assert!(!field.read_with(cx, |field, cx| field.input.read(cx).invalid));
    }

    #[gpui::test]
    fn screen_readers_get_a_spin_button(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field.range(0., 9.).default_value(5.));
        cx.simulate_accessibility_activation();
        cx.simulate_keystrokes("tab");
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        for part in [
            r#""role": "SpinButton""#,
            r#""numeric_value": 5.0"#,
            r#""min_numeric_value": 0.0"#,
            r#""max_numeric_value": 9.0"#,
            r#""Increment""#,
            r#""Decrement""#,
            r#""label": "Increase Quantity""#,
            r#""label": "Decrease Quantity""#,
        ] {
            assert!(tree.contains(part), "{part} in {tree}");
        }

        let on_step = field.read_with(cx, |field, cx| {
            field.input.read(cx).spin.as_ref().unwrap().on_step.clone()
        });
        cx.update(|window, cx| on_step(-1., window, cx));
        assert_eq!(state(&field, cx).0, 4.);
    }

    #[test]
    #[should_panic(expected = "greater than 0")]
    fn refuses_an_empty_step() {
        let mut cx = TestAppContext::single();
        cx.new(|cx| NumberInput::new("Quantity", cx).step(0.));
    }
}
