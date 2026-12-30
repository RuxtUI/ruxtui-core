use gpui::{
    App, ClickEvent, CursorStyle, ElementId, IntoElement, RenderOnce, Role, SharedString, Styled,
    Window, div, prelude::*, px,
};

use super::{
    Align, Calendar, CalendarNames, Date, DateRange, Icon, IconName, Popover, Weekday,
    calendar::Selection, focus,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space},
};

type Format = Box<dyn Fn(&Date) -> SharedString>;

/// Field that picks a date, or a range of dates, in a [`Calendar`] that opens below it.
///
/// It is controlled: the caller keeps the date, passes it to
/// [`selected`](Self::selected) and updates it in [`on_change`](Self::on_change). For a
/// range, use [`selected_range`](Self::selected_range) and
/// [`on_range_change`](Self::on_range_change) instead. It fills the width of its
/// container.
///
/// Enter, Space and Down open the calendar at the selected day, where the keys are those
/// of [`Calendar`]. Picking the day, or the second end of a range, closes it and gives
/// the focus back to the field. So does Escape, which picks nothing. A date cannot be
/// typed.
///
/// ```
/// # use ruxtui::{Date, DatePicker};
/// DatePicker::new("due", "Due date")
///     .placeholder("Pick a date")
///     .selected(Date::new(2026, 12, 29))
///     .earliest(Date::today())
///     .format(|date| format!("{}/{}/{}", date.day(), date.month(), date.year()))
///     .on_change(|date, _window, _cx| println!("{date}"));
/// ```
#[derive(IntoElement)]
pub struct DatePicker {
    id: ElementId,
    label: SharedString,
    placeholder: SharedString,
    calendar: Calendar,
    format: Format,
    size: ControlSize,
    disabled: bool,
    invalid: bool,
}

impl DatePicker {
    /// Creates a date picker without a date. Screen readers announce `label`. The `id`
    /// must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let (id, label) = (id.into(), label.into());
        Self {
            calendar: Calendar::new(id.clone(), label.clone()),
            id,
            label,
            placeholder: SharedString::default(),
            format: Box::new(|date| date.to_string().into()),
            size: ControlSize::default(),
            disabled: false,
            invalid: false,
        }
    }

    /// Text shown while there is no date.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets the selected day.
    pub fn selected(mut self, date: Option<Date>) -> Self {
        self.calendar = self.calendar.selected(date);
        self
    }

    /// Makes it pick a range, and sets the selected one.
    pub fn selected_range(mut self, range: Option<DateRange>) -> Self {
        self.calendar = self.calendar.selected_range(range);
        self
    }

    /// Sets how the field writes a date. By default it is like `2026-12-29`. In a range,
    /// it writes each end.
    pub fn format<T: Into<SharedString>>(mut self, format: impl Fn(&Date) -> T + 'static) -> Self {
        self.format = Box::new(move |date| format(date).into());
        self
    }

    /// Sets the day marked as the current one. By default it is [`Date::today`].
    pub fn today(mut self, date: Date) -> Self {
        self.calendar = self.calendar.today(date);
        self
    }

    /// Sets the first day the user can pick.
    pub fn earliest(mut self, date: Date) -> Self {
        self.calendar = self.calendar.earliest(date);
        self
    }

    /// Sets the last day the user can pick.
    pub fn latest(mut self, date: Date) -> Self {
        self.calendar = self.calendar.latest(date);
        self
    }

    /// Disables the days for which `filter` returns `true`. A range can still go over
    /// them.
    pub fn disabled_days(mut self, filter: impl Fn(&Date) -> bool + 'static) -> Self {
        self.calendar = self.calendar.disabled_days(filter);
        self
    }

    /// Sets the day in the first column. By default it is Sunday.
    pub fn first_weekday(mut self, weekday: Weekday) -> Self {
        self.calendar = self.calendar.first_weekday(weekday);
        self
    }

    /// Replaces the English names of the calendar.
    pub fn names(mut self, names: CalendarNames) -> Self {
        self.calendar = self.calendar.names(names);
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the date as invalid.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Called with the day the user picked.
    pub fn on_change(mut self, handler: impl Fn(&Date, &mut Window, &mut App) + 'static) -> Self {
        self.calendar = self.calendar.on_change(handler);
        self
    }

    /// Called with the new range after each pick. It has no end after the first one.
    pub fn on_range_change(
        mut self,
        handler: impl Fn(&DateRange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.calendar = self.calendar.on_range_change(handler);
        self
    }

    /// Text of the selection.
    fn value(&self) -> Option<SharedString> {
        match self.calendar.selection {
            Selection::Day(date) => date.map(|date| (self.format)(&date)),
            Selection::Range(range) => range.map(|range| {
                let start = (self.format)(&range.start);
                match range.end {
                    Some(end) => format!("{start} - {}", (self.format)(&end)).into(),
                    None => start,
                }
            }),
        }
    }
}

impl RenderOnce for DatePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let focus_visible = !self.disabled && focus::is_visible(&focus, window);
        let state = window.use_keyed_state((self.id.clone(), "open"), cx, |_, _| false);
        if self.disabled {
            state.update(cx, |open, _| *open = false);
        }
        let open = *state.read(cx);
        let set_open = move |open: bool, cx: &mut App| {
            state.update(cx, |state, cx| {
                *state = open;
                cx.notify();
            });
        };

        let value = self.value();
        let theme = cx.theme();
        let colors = &theme.colors;
        let hover = colors.input.opacity(if theme.is_dark() { 0.5 } else { 0. });
        let radius = match self.size {
            ControlSize::Sm => theme.radius_sm(),
            ControlSize::Md | ControlSize::Lg => theme.radius,
        };
        let border = if self.invalid {
            colors.destructive
        } else if focus_visible {
            colors.ring
        } else {
            colors.input
        };
        // The focus comes first: unlike a text field, there is no caret to show it.
        let ring = if focus_visible {
            Some(colors.ring.opacity(0.5))
        } else {
            let alpha = if theme.is_dark() { 0.4 } else { 0.2 };
            self.invalid.then(|| colors.destructive.opacity(alpha))
        };

        let field = div()
            .id(self.id.clone())
            .role(Role::ComboBox)
            .aria_label(self.label.clone())
            .aria_expanded(open)
            .when_some(value.clone(), |this, value| this.aria_value(value))
            .aria_placeholder(self.placeholder.clone())
            .debug_selector(|| "ruxtui-date-picker".into())
            .flex()
            .items_center()
            .gap(px(6.))
            .w_full()
            .h(self.size.height())
            .pl(ControlSize::PADDING)
            .pr(space::SM)
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(theme.control_fill())
            .text_color(if value.is_some() {
                colors.foreground
            } else {
                colors.muted_foreground
            })
            .text_token(self.size.text())
            .when_some(ring, |this, color| this.child(focus::ring(color, radius)))
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                let (press, click) = (set_open.clone(), set_open.clone());
                focus::track(this, &focus, cx)
                    .cursor_pointer()
                    .hover(|style| style.bg(hover))
                    .on_key_down(move |event, _, cx| {
                        let keystroke = &event.keystroke;
                        if keystroke.modifiers.modified()
                            || !matches!(keystroke.key.as_str(), "enter" | "space" | "down")
                        {
                            return;
                        }
                        // The key that picked a day may still be down.
                        if !event.is_held {
                            press(true, cx);
                        }
                        cx.stop_propagation();
                    })
                    .on_click(move |event, _, cx| {
                        // Key presses are handled on key down.
                        if !matches!(event, ClickEvent::Keyboard(_)) {
                            click(!open, cx);
                        }
                    })
            })
            .child(Icon::new(IconName::Calendar).color(colors.muted_foreground))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(value.unwrap_or(self.placeholder)),
            );

        let close = set_open.clone();
        Popover::of_field(self.id, self.label, field.into_any_element())
            .open(open)
            .align(Align::Start)
            .on_open_change(move |open, _, cx| set_open(*open, cx))
            .w_auto()
            .p_0()
            .child(self.calendar.in_popup(move |_, cx| close(false, cx)))
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{
        Bounds, KeyDownEvent, Keystroke, Modifiers, Pixels, TestAppContext, VisualTestContext,
        point, size,
    };

    use super::*;
    use crate::{
        Theme,
        components::testing::{click, draw, press, size_of},
    };

    const FIELD: &str = "ruxtui-date-picker";
    const CONTENT: &str = "ruxtui-popover";

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).unwrap()
    }

    fn picker() -> DatePicker {
        DatePicker::new("due", "Due date")
            .placeholder("Pick a date")
            .today(date(2026, 12, 29))
    }

    /// Everything the picker reported, the last being the selection.
    type Changes<T> = Rc<RefCell<Vec<T>>>;

    fn open(
        cx: &mut TestAppContext,
        configure: impl Fn(DatePicker) -> DatePicker + 'static,
    ) -> (Changes<Date>, &mut VisualTestContext) {
        let changes = Changes::default();
        let log = changes.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            let selected = log.borrow().last().copied();
            div()
                .w(px(240.))
                .child(
                    configure(picker().selected(selected)).on_change(move |date, window, _| {
                        log.borrow_mut().push(*date);
                        window.refresh();
                    }),
                )
        });
        (changes, cx)
    }

    fn open_range(cx: &mut TestAppContext) -> (Changes<DateRange>, &mut VisualTestContext) {
        let changes = Changes::default();
        let log = changes.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            let selected = log.borrow().last().copied();
            div()
                .w(px(240.))
                .child(picker().selected_range(selected).on_range_change(
                    move |range, window, _| {
                        log.borrow_mut().push(*range);
                        window.refresh();
                    },
                ))
        });
        (changes, cx)
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.debug_bounds(CONTENT).is_some()
    }

    fn focused_day(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        cx.debug_bounds("ruxtui-calendar-focus")
    }

    fn announced(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    #[gpui::test]
    fn has_the_sizes_of_a_select_and_fills_the_width(cx: &mut TestAppContext) {
        for (size, height) in [
            (ControlSize::Sm, 28.),
            (ControlSize::Md, 32.),
            (ControlSize::Lg, 36.),
        ] {
            let (_, cx) = open(cx, move |picker| picker.size(size));
            assert_eq!(size_of(cx, FIELD), (240., height));
        }
    }

    #[gpui::test]
    fn a_click_opens_and_closes_it(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |picker| picker);
        assert!(!is_open(cx));
        click(cx, FIELD);
        assert!(is_open(cx));
        let field = cx.debug_bounds(FIELD).unwrap();
        let content = cx.debug_bounds(CONTENT).unwrap();
        assert_eq!(content.left(), field.left());
        assert_eq!(content.top() - field.bottom(), px(4.));
        // The calendar and the border.
        assert_eq!(content.size.width, px(214.));
        click(cx, FIELD);
        assert!(!is_open(cx));

        click(cx, FIELD);
        cx.simulate_click(point(px(600.), px(500.)), Modifiers::default());
        assert!(!is_open(cx));
        assert!(changes.borrow().is_empty());
    }

    #[gpui::test]
    fn a_picked_day_closes_it_and_returns_the_focus(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |picker| picker);
        click(cx, FIELD);
        click(cx, "ruxtui-day-2026-12-10");
        assert_eq!(*changes.borrow(), [date(2026, 12, 10)]);
        assert!(!is_open(cx));
        press(cx, "enter");
        assert!(is_open(cx), "focus is back on the field");
        assert_eq!(focused_day(cx), cx.debug_bounds("ruxtui-day-2026-12-10"));
    }

    #[gpui::test]
    fn the_selected_day_closes_it_without_a_change(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |picker| picker);
        for _ in 0..2 {
            click(cx, FIELD);
            click(cx, "ruxtui-day-2026-12-10");
            assert!(!is_open(cx));
        }
        press(cx, "enter enter");
        assert!(!is_open(cx));
        assert_eq!(changes.borrow().len(), 1);
    }

    #[gpui::test]
    fn works_with_the_keyboard(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |picker| picker);
        press(cx, "tab a ctrl-down");
        assert!(!is_open(cx));
        for (key, expected) in [
            ("enter", date(2026, 12, 30)),
            ("space", date(2026, 12, 31)),
            ("down", date(2027, 1, 1)),
        ] {
            press(cx, key);
            assert!(is_open(cx), "{key}");
            press(cx, "right enter");
            assert!(!is_open(cx), "{key}");
            assert_eq!(changes.borrow().last(), Some(&expected), "{key}");
        }
        press(cx, "down right escape");
        assert!(!is_open(cx));
        assert_eq!(changes.borrow().len(), 3);
        press(cx, "down");
        assert_eq!(
            focused_day(cx),
            cx.debug_bounds("ruxtui-day-2027-01-01"),
            "it opens at the selection again"
        );
    }

    #[gpui::test]
    fn tab_stays_inside_the_calendar(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |picker| picker);
        press(cx, "tab enter tab");
        assert!(focused_day(cx).is_none());
        press(cx, "tab tab");
        assert!(focused_day(cx).is_some());
        assert!(is_open(cx));
    }

    #[gpui::test]
    fn a_held_key_does_not_open_it_again(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |picker| picker);
        press(cx, "tab enter");
        for is_held in [false, true, true] {
            cx.simulate_event(KeyDownEvent {
                keystroke: Keystroke::parse("enter").unwrap(),
                is_held,
                prefer_character_input: false,
            });
        }
        press(cx, "a");
        assert_eq!(changes.borrow().len(), 1);
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn a_range_closes_at_the_second_pick(cx: &mut TestAppContext) {
        let (changes, cx) = open_range(cx);
        click(cx, FIELD);
        click(cx, "ruxtui-day-2026-12-18");
        assert!(is_open(cx));
        click(cx, "ruxtui-day-2026-12-08");
        assert!(!is_open(cx));
        let whole = DateRange {
            start: date(2026, 12, 8),
            end: Some(date(2026, 12, 18)),
        };
        assert_eq!(changes.borrow().last(), Some(&whole));

        press(cx, "enter enter");
        assert!(is_open(cx), "a new range starts");
        press(cx, "enter");
        assert!(!is_open(cx), "one day is a range too");
        assert_eq!(changes.borrow().len(), 4);
    }

    #[gpui::test]
    fn keeps_its_size_and_place_in_every_month(cx: &mut TestAppContext) {
        // From four weeks to six, with room only above the field.
        let cx = draw(cx, || {
            div()
                .pt(px(400.))
                .child(picker().selected(Some(date(2026, 1, 15))))
        });
        cx.simulate_resize(size(px(800.), px(500.)));
        click(cx, FIELD);
        let bounds = cx.debug_bounds(CONTENT).unwrap();
        assert!(bounds.bottom() < cx.debug_bounds(FIELD).unwrap().top());
        for _ in 0..8 {
            click(cx, "ruxtui-calendar-next");
            assert_eq!(cx.debug_bounds(CONTENT).unwrap(), bounds);
        }
        assert!(cx.debug_bounds("ruxtui-day-2026-09-15").is_some());
    }

    #[gpui::test]
    fn keeps_the_limits_of_the_calendar(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |picker| {
            picker
                .earliest(date(2026, 12, 10))
                .latest(date(2026, 12, 20))
                .disabled_days(|date| date.weekday() == Weekday::Monday)
                .first_weekday(Weekday::Monday)
        });
        click(cx, FIELD);
        for day in [
            "ruxtui-day-2026-12-09",
            "ruxtui-day-2026-12-21",
            "ruxtui-day-2026-12-14",
        ] {
            click(cx, day);
            assert!(is_open(cx), "{day}");
        }
        assert!(changes.borrow().is_empty());
        let monday = cx.debug_bounds("ruxtui-day-2026-12-14").unwrap();
        let sunday = cx.debug_bounds("ruxtui-day-2026-12-20").unwrap();
        assert!(monday.left() < sunday.left());
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let disabled = Rc::new(RefCell::new(true));
        let state = disabled.clone();
        let (_, cx) = open(cx, move |picker| picker.disabled(*state.borrow()));
        click(cx, FIELD);
        press(cx, "tab enter");
        assert!(!is_open(cx));

        *disabled.borrow_mut() = false;
        cx.update(|window, _| window.refresh());
        click(cx, FIELD);
        assert!(is_open(cx));
        *disabled.borrow_mut() = true;
        cx.update(|window, _| window.refresh());
        assert!(!is_open(cx), "it closes");
    }

    #[gpui::test]
    fn draws_as_invalid_in_both_themes(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |picker| picker.invalid(true));
        for theme in [Theme::light(), Theme::dark()] {
            cx.update(|_, cx| theme.apply(cx));
            press(cx, "tab down");
            assert!(is_open(cx));
            press(cx, "escape");
        }
    }

    #[gpui::test]
    fn announces_the_label_the_date_and_the_calendar(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |picker| {
            picker
                .format(|date| format!("day {}", date.day()))
                .names(CalendarNames {
                    next_month: "Forward".into(),
                    ..CalendarNames::default()
                })
        });
        let tree = announced(cx);
        for text in ["\"Due date\"", "\"Pick a date\""] {
            assert!(tree.contains(text), "{text}");
        }
        assert!(!tree.contains("Forward"));
        click(cx, FIELD);
        assert!(announced(cx).contains("Forward"));
        click(cx, "ruxtui-day-2026-12-10");
        assert!(announced(cx).contains("\"day 10\""));
    }

    #[test]
    fn writes_the_selection() {
        let start = date(2026, 12, 8);
        let range =
            |end| DatePicker::new("stay", "Stay").selected_range(Some(DateRange { start, end }));
        assert_eq!(picker().value(), None);
        assert_eq!(
            picker().selected(Some(start)).value().unwrap(),
            "2026-12-08"
        );
        assert_eq!(range(None).value().unwrap(), "2026-12-08");
        let whole = range(Some(date(2026, 12, 18)))
            .format(|date| format!("{}/{}", date.day(), date.month()));
        assert_eq!(whole.value().unwrap(), "8/12 - 18/12");
    }
}
