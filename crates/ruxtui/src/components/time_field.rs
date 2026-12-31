use std::{fmt, rc::Rc};

use gpui::{
    AccessibleAction, App, CursorStyle, ElementId, Entity, FocusHandle, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, RenderOnce, Role, SharedString, Styled, Window, div, prelude::*,
    px,
};

use super::focus;
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _},
};

const EMPTY: &str = "--";

/// Time of a day, without a date or a time zone.
///
/// ```
/// # use ruxtui::Time;
/// let start = Time::new(9, 30, 0).unwrap();
/// assert_eq!(start.to_string(), "09:30:00");
/// assert!(start < Time::new(17, 0, 0).unwrap());
/// assert_eq!(Time::new(24, 0, 0), None);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time {
    hour: u8,
    minute: u8,
    second: u8,
}

impl Time {
    /// Creates a time, or `None` if it does not exist. The hour goes from 0 to 23.
    pub fn new(hour: u8, minute: u8, second: u8) -> Option<Self> {
        (hour < 24 && minute < 60 && second < 60).then_some(Self {
            hour,
            minute,
            second,
        })
    }

    /// Hour, from 0 to 23.
    pub fn hour(self) -> u8 {
        self.hour
    }

    /// Minute, from 0 to 59.
    pub fn minute(self) -> u8 {
        self.minute
    }

    /// Second, from 0 to 59.
    pub fn second(self) -> u8 {
        self.second
    }
}

/// Writes the time as `09:30:00`.
impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

/// Words a [`TimeField`] shows and announces. The default is English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeFieldNames {
    /// Name of the hour for screen readers.
    pub hour: SharedString,
    /// Name of the minute for screen readers.
    pub minute: SharedString,
    /// Name of the second for screen readers.
    pub second: SharedString,
    /// Name of the part that picks the half of the day, for screen readers.
    pub period: SharedString,
    /// Hours before noon.
    pub am: SharedString,
    /// Hours from noon.
    pub pm: SharedString,
}

impl Default for TimeFieldNames {
    fn default() -> Self {
        Self {
            hour: "Hour".into(),
            minute: "Minute".into(),
            second: "Second".into(),
            period: "AM or PM".into(),
            am: "AM".into(),
            pm: "PM".into(),
        }
    }
}

type ChangeHandler = Rc<dyn Fn(&Option<Time>, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Hour,
    Minute,
    Second,
    Period,
}

impl Part {
    fn id(self) -> &'static str {
        match self {
            Self::Hour => "ruxtui-time-hour",
            Self::Minute => "ruxtui-time-minute",
            Self::Second => "ruxtui-time-second",
            Self::Period => "ruxtui-time-period",
        }
    }

    fn limits(self, twelve_hours: bool) -> (u8, u8) {
        match self {
            Self::Hour if twelve_hours => (1, 12),
            Self::Hour => (0, 23),
            Self::Minute | Self::Second => (0, 59),
            Self::Period => (0, 1),
        }
    }
}

/// What the parts show. A time that is missing a part is not a value yet, so the caller
/// does not have it.
#[derive(Clone, Copy, Default, PartialEq)]
struct Parts {
    twelve_hours: bool,
    /// From 1 to 12 with [`Self::twelve_hours`].
    hour: Option<u8>,
    minute: Option<u8>,
    second: Option<u8>,
    /// 0 before noon, 1 from noon.
    period: Option<u8>,
}

impl Parts {
    fn new(time: Option<Time>, twelve_hours: bool) -> Self {
        Self {
            twelve_hours,
            hour: time.map(|time| match time.hour % 12 {
                _ if !twelve_hours => time.hour,
                0 => 12,
                hour => hour,
            }),
            minute: time.map(|time| time.minute),
            second: time.map(|time| time.second),
            period: time.map(|time| time.hour / 12),
        }
    }

    fn get(&self, part: Part) -> Option<u8> {
        match part {
            Part::Hour => self.hour,
            Part::Minute => self.minute,
            Part::Second => self.second,
            Part::Period => self.period,
        }
    }

    fn set(&mut self, part: Part, value: Option<u8>) {
        let slot = match part {
            Part::Hour => &mut self.hour,
            Part::Minute => &mut self.minute,
            Part::Second => &mut self.second,
            Part::Period => &mut self.period,
        };
        *slot = value;
    }

    fn time(&self, with_seconds: bool) -> Option<Time> {
        let hour = if self.twelve_hours {
            self.hour? % 12 + self.period? * 12
        } else {
            self.hour?
        };
        let second = if with_seconds {
            self.second?
        } else {
            self.second.unwrap_or(0)
        };
        Time::new(hour, self.minute?, second)
    }
}

#[derive(Default)]
struct State {
    parts: Parts,
    /// The value that the parts stand for.
    value: Option<Time>,
    /// First digit of a part that can get another one.
    typed: Option<(Part, u8)>,
}

/// Field for a time of the day, edited one part at a time.
///
/// It is controlled: the caller keeps the time, passes it to [`value`](Self::value) and
/// updates it in [`on_change`](Self::on_change). It gives `None` while a part is empty.
///
/// Tab stops once in the field, and Left and Right move between the parts. Digits write
/// a part and go on to the next one when it is complete. Up and Down change it by one,
/// and Backspace empties it. With [`twelve_hours`](Self::twelve_hours), the first letters
/// of AM and PM pick one of them.
///
/// ```
/// # use ruxtui::{Time, TimeField};
/// TimeField::new("start", "Start time")
///     .value(Time::new(9, 30, 0))
///     .on_change(|time, _window, _cx| println!("{time:?}"));
/// ```
#[derive(IntoElement)]
pub struct TimeField {
    id: ElementId,
    label: SharedString,
    value: Option<Time>,
    twelve_hours: bool,
    seconds: bool,
    names: TimeFieldNames,
    size: ControlSize,
    disabled: bool,
    invalid: bool,
    on_change: Option<ChangeHandler>,
}

impl TimeField {
    /// Creates an empty field with hours from 0 to 23 and minutes. Screen readers
    /// announce `label`. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: None,
            twelve_hours: false,
            seconds: false,
            names: TimeFieldNames::default(),
            size: ControlSize::default(),
            disabled: false,
            invalid: false,
            on_change: None,
        }
    }

    /// Sets the current time.
    pub fn value(mut self, value: Option<Time>) -> Self {
        self.value = value;
        self
    }

    /// Shows hours from 1 to 12, with AM or PM.
    pub fn twelve_hours(mut self, twelve_hours: bool) -> Self {
        self.twelve_hours = twelve_hours;
        self
    }

    /// Shows the seconds. Without them, a new time has 0 seconds and an edited one keeps
    /// the seconds it had.
    pub fn seconds(mut self, seconds: bool) -> Self {
        self.seconds = seconds;
        self
    }

    /// Sets the words, for other languages.
    pub fn names(mut self, names: TimeFieldNames) -> Self {
        self.names = names;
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

    /// Marks the time as invalid.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Called with the time the user entered, or `None` when they emptied a part of it.
    pub fn on_change(
        mut self,
        handler: impl Fn(&Option<Time>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// What the keys of a part need.
#[derive(Clone)]
struct Editor {
    state: Entity<State>,
    order: Rc<[Part]>,
    handles: Rc<[FocusHandle]>,
    seconds: bool,
    names: TimeFieldNames,
    on_change: Option<ChangeHandler>,
}

impl Editor {
    fn set(&self, part: Part, value: Option<u8>, window: &mut Window, cx: &mut App) {
        let (before, after) = self.state.update(cx, |state, cx| {
            state.typed = None;
            state.parts.set(part, value);
            let before = state.value;
            state.value = state.parts.time(self.seconds);
            cx.notify();
            (before, state.value)
        });
        if let Some(on_change) = &self.on_change
            && before != after
        {
            on_change(&after, window, cx);
        }
    }

    fn step(&self, part: Part, up: bool, window: &mut Window, cx: &mut App) {
        let parts = self.state.read(cx).parts;
        let (min, max) = part.limits(parts.twelve_hours);
        let next = match (parts.get(part), up) {
            (None, true) => min,
            (None, false) => max,
            (Some(value), true) if value >= max => min,
            (Some(value), true) => value + 1,
            (Some(value), false) if value <= min => max,
            (Some(value), false) => value - 1,
        };
        self.set(part, Some(next), window, cx);
    }

    fn type_digit(&self, index: usize, digit: u8, window: &mut Window, cx: &mut App) {
        let part = self.order[index];
        let state = self.state.read(cx);
        let (min, max) = part.limits(state.parts.twelve_hours);
        let first = state
            .typed
            .filter(|(typed, _)| *typed == part)
            .map(|(_, first)| first);
        let both = first
            .map(|first| first * 10 + digit)
            .filter(|both| (min..=max).contains(both));
        if let Some(both) = both {
            self.set(part, Some(both), window, cx);
            self.go_to(index + 1, window, cx);
            return;
        }
        // A 0 can only be the start of an hour from 1 to 12.
        if digit >= min {
            self.set(part, Some(digit), window, cx);
        }
        if digit * 10 > max {
            self.go_to(index + 1, window, cx);
        } else {
            self.state
                .update(cx, |state, _| state.typed = Some((part, digit)));
        }
    }

    fn go_to(&self, index: usize, window: &mut Window, cx: &mut App) {
        if let Some(handle) = self.handles.get(index) {
            self.state.update(cx, |state, _| state.typed = None);
            window.focus(handle, cx);
            focus::reveal(window, cx);
        }
    }

    fn on_key_down(&self, index: usize, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let part = self.order[index];
        match keystroke.key.as_str() {
            "left" => self.go_to(index.wrapping_sub(1), window, cx),
            "right" => self.go_to(index + 1, window, cx),
            "up" => self.step(part, true, window, cx),
            "down" => self.step(part, false, window, cx),
            "backspace" if self.state.read(cx).parts.get(part).is_none() => {
                self.go_to(index.wrapping_sub(1), window, cx);
            }
            "backspace" | "delete" => self.set(part, None, window, cx),
            key => {
                // On some layouts the digits need Shift, and only the character has them.
                let text = keystroke.key_char.as_deref().unwrap_or(key);
                let Some(character) = text.chars().next().filter(|_| text.chars().count() == 1)
                else {
                    return;
                };
                if part == Part::Period {
                    let Some(period) = self.period_for(character) else {
                        return;
                    };
                    self.set(part, Some(period), window, cx);
                } else {
                    let Some(digit) = character.to_digit(10) else {
                        return;
                    };
                    self.type_digit(index, digit as u8, window, cx);
                }
            }
        }
        cx.stop_propagation();
    }

    fn period_for(&self, character: char) -> Option<u8> {
        let starts_with = |name: &SharedString| {
            name.chars()
                .next()
                .is_some_and(|first| first.to_lowercase().eq(character.to_lowercase()))
        };
        match (starts_with(&self.names.am), starts_with(&self.names.pm)) {
            (true, false) => Some(0),
            (false, true) => Some(1),
            _ => None,
        }
    }

    fn text(&self, part: Part, value: Option<u8>) -> SharedString {
        match (part, value) {
            (_, None) => EMPTY.into(),
            (Part::Period, Some(0)) => self.names.am.clone(),
            (Part::Period, Some(_)) => self.names.pm.clone(),
            (_, Some(value)) => format!("{value:02}").into(),
        }
    }

    fn segment(
        &self,
        index: usize,
        parts: &Parts,
        disabled: bool,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement {
        let part = self.order[index];
        let colors = &cx.theme().colors;
        let handle = &self.handles[index];
        let focused = !disabled && handle.is_focused(window);
        let value = parts.get(part);
        let text = self.text(part, value);
        let name = match part {
            Part::Hour => &self.names.hour,
            Part::Minute => &self.names.minute,
            Part::Second => &self.names.second,
            Part::Period => &self.names.period,
        };
        let (min, max) = part.limits(parts.twelve_hours);

        div()
            .id(part.id())
            .debug_selector(move || part.id().into())
            .role(Role::SpinButton)
            .aria_label(name.clone())
            .aria_value(text.clone())
            .aria_min_numeric_value(min.into())
            .aria_max_numeric_value(max.into())
            .when_some(value, |this, value| this.aria_numeric_value(value.into()))
            .px(px(2.))
            .rounded(px(4.))
            .text_color(if focused {
                colors.primary_foreground
            } else if value.is_none() {
                colors.muted_foreground
            } else {
                colors.foreground
            })
            .when(focused, |this| this.bg(colors.primary))
            .child(text)
            .when(!disabled, |this| {
                let action = |up| {
                    let editor = self.clone();
                    move |_: Option<&_>, window: &mut Window, cx: &mut App| {
                        editor.step(part, up, window, cx);
                    }
                };
                let (keys, press) = (self.clone(), self.clone());
                focus::track(this, handle, cx)
                    .on_a11y_action(AccessibleAction::Increment, action(true))
                    .on_a11y_action(AccessibleAction::Decrement, action(false))
                    .on_key_down(move |event, window, cx| {
                        keys.on_key_down(index, event, window, cx);
                    })
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        press.press(index, window, cx);
                    })
            })
    }

    fn press(&self, index: usize, window: &mut Window, cx: &mut App) {
        self.go_to(index, window, cx);
        // Otherwise the field, or a focusable parent such as a dialog, takes the focus.
        window.prevent_default();
        cx.stop_propagation();
    }
}

impl RenderOnce for TimeField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut order = vec![Part::Hour, Part::Minute];
        if self.seconds {
            order.push(Part::Second);
        }
        if self.twelve_hours {
            order.push(Part::Period);
        }
        let ids = order.iter().map(|part| (self.id.clone(), part.id()).into());
        let handles = focus::roving(ids.collect::<Vec<ElementId>>(), 0, window, cx);
        let focused = handles.iter().position(|handle| handle.is_focused(window));

        let state = window.use_keyed_state((self.id.clone(), "parts"), cx, |_, _| State::default());
        let parts = state.update(cx, |state, _| {
            if state.value != self.value || state.parts.twelve_hours != self.twelve_hours {
                state.value = self.value;
                state.parts = Parts::new(self.value, self.twelve_hours);
                state.typed = None;
            }
            if state
                .typed
                .is_some_and(|(typed, _)| focused.map(|index| order[index]) != Some(typed))
            {
                state.typed = None;
            }
            state.parts
        });

        let editor = Editor {
            state,
            order: order.into(),
            handles: handles.into(),
            seconds: self.seconds,
            names: self.names,
            on_change: self.on_change,
        };

        let theme = cx.theme();
        let colors = &theme.colors;
        let (border, ring) = if self.invalid {
            let alpha = if theme.is_dark() { 0.4 } else { 0.2 };
            (colors.destructive, Some(colors.destructive.opacity(alpha)))
        } else if !self.disabled && focused.is_some() {
            (colors.ring, Some(colors.ring.opacity(0.5)))
        } else {
            (colors.input, None)
        };
        let radius = theme.radius;
        let mut segments = Vec::new();
        for (index, part) in editor.order.iter().enumerate() {
            if index > 0 {
                segments.push(
                    div()
                        .text_color(colors.muted_foreground)
                        .child(if *part == Part::Period { " " } else { ":" })
                        .into_any_element(),
                );
            }
            segments.push(
                editor
                    .segment(index, &parts, self.disabled, window, cx)
                    .into_any_element(),
            );
        }

        div()
            .id(self.id)
            .debug_selector(|| "ruxtui-time-field".into())
            .role(Role::Group)
            .aria_label(self.label)
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(self.size.height())
            // The parts have padding too, which lines the text up with other fields.
            .pl(px(8.))
            .pr(ControlSize::PADDING)
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(theme.control_fill())
            .text_token(self.size.text())
            .when_some(ring, |this, color| this.child(focus::ring(color, radius)))
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                this.cursor_default()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        let empty = editor
                            .order
                            .iter()
                            .position(|part| parts.get(*part).is_none());
                        editor.press(empty.unwrap_or(0), window, cx);
                    })
            })
            .children(segments)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{Keystroke, Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        Button, Theme,
        components::testing::{click, draw, measure},
    };

    #[derive(Clone, Default)]
    struct Form {
        time: Rc<Cell<Option<Time>>>,
        changes: Rc<RefCell<Vec<Option<Time>>>>,
        twelve_hours: Rc<Cell<bool>>,
        seconds: bool,
        disabled: bool,
        /// The caller does not keep the changes.
        refuses: bool,
    }

    fn at(hour: u8, minute: u8) -> Option<Time> {
        Time::new(hour, minute, 0)
    }

    fn open(cx: &mut TestAppContext, form: &Form) -> VisualTestContext {
        let form = form.clone();
        draw(cx, move || {
            let state = form.clone();
            div()
                .w(px(200.))
                .child(
                    TimeField::new("start", "Start")
                        .value(form.time.get())
                        .twelve_hours(form.twelve_hours.get())
                        .seconds(form.seconds)
                        .disabled(form.disabled)
                        .on_change(move |time, window, _| {
                            state.changes.borrow_mut().push(*time);
                            if !state.refuses {
                                state.time.set(*time);
                            }
                            window.refresh();
                        }),
                )
                .child(Button::new("next", "Next"))
        })
        .clone()
    }

    fn tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    #[test]
    fn a_time_exists_or_is_none() {
        assert_eq!(Time::new(24, 0, 0), None);
        assert_eq!(Time::new(0, 60, 0), None);
        assert_eq!(Time::new(0, 0, 60), None);
        let time = Time::new(23, 5, 9).unwrap();
        assert_eq!((time.hour(), time.minute(), time.second()), (23, 5, 9));
        assert_eq!(time.to_string(), "23:05:09");
    }

    #[test]
    fn twelve_hour_parts_keep_the_time() {
        for (hour, shown, period) in [(0, 12, 0), (1, 1, 0), (11, 11, 0), (12, 12, 1), (23, 11, 1)]
        {
            let parts = Parts::new(at(hour, 5), true);
            assert_eq!((parts.hour, parts.period), (Some(shown), Some(period)));
            assert_eq!(parts.time(false), at(hour, 5));
        }
    }

    #[gpui::test]
    fn digits_fill_the_parts_in_order(cx: &mut TestAppContext) {
        for (keys, expected) in [
            ("0 9 3 0", at(9, 30)),
            ("9 3 0", at(9, 30)),
            ("2 3 5 9", at(23, 59)),
            ("2 5 7", at(5, 7)),
            ("1 right 5", at(1, 5)),
            ("0 0 0 0", at(0, 0)),
        ] {
            let form = Form::default();
            let mut cx = open(cx, &form);
            cx.simulate_keystrokes("tab");
            cx.simulate_keystrokes(keys);
            assert_eq!(form.time.get(), expected, "{keys}");
        }
    }

    #[gpui::test]
    fn a_time_without_every_part_is_not_reported(cx: &mut TestAppContext) {
        let form = Form::default();
        let mut cx = open(cx, &form);
        cx.simulate_keystrokes("tab 1 2");
        assert!(form.changes.borrow().is_empty());
        cx.simulate_keystrokes("4 5");
        assert_eq!(form.changes.take(), [at(12, 4), at(12, 45)]);
        cx.simulate_keystrokes("backspace");
        assert_eq!(form.changes.take(), [None]);
        // An empty part goes back to the one before it, which kept its number.
        cx.simulate_keystrokes("backspace up right 9");
        assert_eq!(form.changes.take(), [at(13, 9)]);
    }

    #[gpui::test]
    fn twelve_hours_take_a_period(cx: &mut TestAppContext) {
        let form = Form::default();
        form.twelve_hours.set(true);
        let mut cx = open(cx, &form);
        cx.simulate_keystrokes("tab 0 9 3 0 p");
        assert_eq!(form.time.get(), at(21, 30));
        cx.simulate_keystrokes("x shift-A");
        assert_eq!(form.time.get(), at(9, 30));
        cx.simulate_keystrokes("up");
        assert_eq!(form.time.get(), at(21, 30));
        cx.simulate_keystrokes("left left 1 2");
        assert_eq!(form.time.get(), at(12, 30));
        cx.simulate_keystrokes("left up");
        assert_eq!(form.time.get(), at(13, 30));

        form.twelve_hours.set(false);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(cx.debug_bounds("ruxtui-time-period").is_none());
        assert!(tree(&mut cx).contains(r#""value": "13""#));
    }

    #[gpui::test]
    fn arrows_step_and_wrap(cx: &mut TestAppContext) {
        let form = Form::default();
        form.time.set(at(23, 0));
        let mut cx = open(cx, &form);
        cx.simulate_keystrokes("tab up");
        assert_eq!(form.time.get(), at(0, 0));
        cx.simulate_keystrokes("down right down");
        assert_eq!(form.time.get(), at(23, 59));

        let form = Form::default();
        let mut cx = open(&mut cx, &form);
        cx.simulate_keystrokes("tab up right down");
        assert_eq!(form.time.get(), at(0, 59));
    }

    #[gpui::test]
    fn seconds_are_shown_or_kept(cx: &mut TestAppContext) {
        let form = Form {
            seconds: true,
            ..Form::default()
        };
        let mut cx = open(cx, &form);
        cx.simulate_keystrokes("tab 1 0 2 0 3 0");
        assert_eq!(form.time.get(), Time::new(10, 20, 30));

        let form = Form::default();
        form.time.set(Time::new(10, 20, 30));
        let mut cx = open(&mut cx, &form);
        cx.simulate_keystrokes("tab up");
        assert_eq!(form.time.get(), Time::new(11, 20, 30));
    }

    #[gpui::test]
    fn the_field_is_a_single_tab_stop(cx: &mut TestAppContext) {
        let form = Form::default();
        let mut cx = open(cx, &form);
        cx.simulate_keystrokes("tab left 1 tab tab");
        // Back at the hour, where a digit starts over.
        cx.simulate_keystrokes("2 right 5");
        assert_eq!(form.time.get(), at(2, 5));
    }

    #[gpui::test]
    fn a_click_picks_a_part_or_the_first_empty_one(cx: &mut TestAppContext) {
        let form = Form::default();
        let mut cx = open(cx, &form);
        let end = |cx: &mut VisualTestContext| {
            let bounds = cx.debug_bounds("ruxtui-time-field").unwrap();
            let end = point(bounds.right() - px(5.), bounds.center().y);
            cx.simulate_click(end, Modifiers::default());
        };
        end(&mut cx);
        cx.simulate_keystrokes("9");
        end(&mut cx);
        cx.simulate_keystrokes("7");
        assert_eq!(form.time.get(), at(9, 7));
        end(&mut cx);
        cx.simulate_keystrokes("8");
        assert_eq!(form.time.get(), at(8, 7));
        click(&mut cx, "ruxtui-time-minute");
        cx.simulate_keystrokes("6");
        assert_eq!(form.time.get(), at(8, 6));
    }

    #[gpui::test]
    fn follows_the_value_of_the_caller(cx: &mut TestAppContext) {
        let form = Form {
            refuses: true,
            ..Form::default()
        };
        form.time.set(at(9, 30));
        let mut cx = open(cx, &form);
        cx.simulate_keystrokes("tab up up");
        assert_eq!(form.changes.take(), [at(10, 30), at(10, 30)]);
        form.time.set(None);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(!tree(&mut cx).contains(r#""value": "09""#));
    }

    #[gpui::test]
    fn leaves_other_keys_alone(cx: &mut TestAppContext) {
        let form = Form::default();
        let mut cx = open(cx, &form);
        cx.simulate_keystrokes("tab ctrl-1 x f5 5 5");
        assert_eq!(form.time.get(), at(5, 5));
        // AZERTY, where the digits need Shift.
        cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke {
                key: "\"".into(),
                key_char: Some("3".into()),
                modifiers: Modifiers::shift(),
            },
            is_held: false,
            prefer_character_input: false,
        });
        assert_eq!(form.time.get(), at(5, 53));
    }

    #[gpui::test]
    fn takes_nothing_while_disabled(cx: &mut TestAppContext) {
        let form = Form {
            disabled: true,
            ..Form::default()
        };
        let mut cx = open(cx, &form);
        click(&mut cx, "ruxtui-time-hour");
        cx.simulate_keystrokes("tab 1 2 3 0");
        assert!(form.changes.borrow().is_empty());
    }

    #[gpui::test]
    fn is_as_tall_as_an_input_in_both_themes(cx: &mut TestAppContext) {
        for size in [ControlSize::Sm, ControlSize::Md, ControlSize::Lg] {
            let cx = draw(cx, move || {
                div()
                    .w(px(200.))
                    .child(TimeField::new("start", "Start").size(size).invalid(true))
            });
            cx.update(|_, cx| Theme::dark().apply(cx));
            cx.run_until_parked();
            assert_eq!(measure(cx), (200., size.height().0 * 16.));
        }
    }

    #[gpui::test]
    fn screen_readers_get_a_spin_button_for_each_part(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            TimeField::new("start", "Start")
                .value(at(21, 30))
                .twelve_hours(true)
                .names(TimeFieldNames {
                    hour: "Hora".into(),
                    ..TimeFieldNames::default()
                })
        });
        cx.simulate_keystrokes("tab");
        let tree = tree(cx);
        for part in [
            r#""role": "SpinButton""#,
            r#""label": "Start""#,
            r#""label": "Hora""#,
            r#""numeric_value": 9.0"#,
            r#""value": "PM""#,
            r#""Increment""#,
        ] {
            assert!(tree.contains(part), "{part} in {tree}");
        }
    }

    #[test]
    fn a_letter_that_both_periods_start_with_picks_none() {
        let mut cx = TestAppContext::single();
        let editor = Editor {
            state: cx.new(|_| State::default()),
            order: Rc::new([]),
            handles: Rc::new([]),
            seconds: false,
            names: TimeFieldNames {
                am: "오전".into(),
                pm: "오후".into(),
                ..TimeFieldNames::default()
            },
            on_change: None,
        };
        assert_eq!(editor.period_for('오'), None);
    }
}
