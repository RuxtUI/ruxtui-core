mod date;

use std::rc::Rc;

use gpui::{
    AnyElement, App, CursorStyle, ElementId, Entity, FocusHandle, IntoElement, KeyDownEvent,
    ParentElement, RenderOnce, Role, SharedString, Styled, Window, div, prelude::*, px,
    transparent_black,
};

pub use self::date::{Date, DateRange, Weekday};
use super::{Button, ButtonVariant, IconName, focus};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

const DAYS_IN_WEEK: usize = 7;

type ChangeHandler = Box<dyn Fn(&Date, &mut Window, &mut App)>;
type RangeHandler = Box<dyn Fn(&DateRange, &mut Window, &mut App)>;
type DayFilter = Box<dyn Fn(&Date) -> bool>;
type CompleteHandler = Box<dyn Fn(&mut Window, &mut App)>;

/// Words a [`Calendar`] shows and announces. The default is English.
///
/// ```
/// # use ruxtui::CalendarNames;
/// let names = CalendarNames {
///     months: [
///         "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto",
///         "septiembre", "octubre", "noviembre", "diciembre",
///     ]
///     .map(Into::into),
///     weekdays: [
///         "domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado",
///     ]
///     .map(Into::into),
///     short_weekdays: ["do", "lu", "ma", "mi", "ju", "vi", "sá"].map(Into::into),
///     month_format: "{month} de {year}".into(),
///     date_format: "{weekday}, {day} de {month} de {year}".into(),
///     previous_month: "Mes anterior".into(),
///     next_month: "Mes siguiente".into(),
///     today: "Hoy".into(),
///     unavailable: "No disponible".into(),
/// };
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarNames {
    /// Months, from January.
    pub months: [SharedString; 12],
    /// Days of the week, from Sunday, for screen readers.
    pub weekdays: [SharedString; 7],
    /// Days of the week, from Sunday, at the top of the columns.
    pub short_weekdays: [SharedString; 7],
    /// Title of a month, with `{month}` and `{year}`.
    pub month_format: SharedString,
    /// Name of a day for screen readers, with `{weekday}`, `{day}`, `{month}` and
    /// `{year}`.
    pub date_format: SharedString,
    /// Name of the button that goes back a month.
    pub previous_month: SharedString,
    /// Name of the button that goes forward a month.
    pub next_month: SharedString,
    /// What screen readers add to the current day.
    pub today: SharedString,
    /// What screen readers add to a day that cannot be picked.
    pub unavailable: SharedString,
}

impl Default for CalendarNames {
    fn default() -> Self {
        Self {
            months: [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ]
            .map(Into::into),
            weekdays: [
                "Sunday",
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
            ]
            .map(Into::into),
            short_weekdays: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"].map(Into::into),
            month_format: "{month} {year}".into(),
            date_format: "{weekday}, {day} {month} {year}".into(),
            previous_month: "Previous month".into(),
            next_month: "Next month".into(),
            today: "Today".into(),
            unavailable: "Unavailable".into(),
        }
    }
}

impl CalendarNames {
    fn month(&self, date: Date) -> SharedString {
        self.fill(&self.month_format, date)
    }

    fn date(&self, date: Date) -> SharedString {
        self.fill(&self.date_format, date)
    }

    fn fill(&self, format: &str, date: Date) -> SharedString {
        format
            .replace("{weekday}", &self.weekdays[date.weekday() as usize])
            .replace("{day}", &date.day().to_string())
            .replace("{month}", &self.months[usize::from(date.month()) - 1])
            .replace("{year}", &date.year().to_string())
            .into()
    }
}

/// Month of days that picks a date or a range of dates.
///
/// It is controlled: the caller keeps the date, passes it to
/// [`selected`](Self::selected) and updates it in [`on_change`](Self::on_change).
/// For a range, use [`selected_range`](Self::selected_range) and
/// [`on_range_change`](Self::on_range_change) instead. The calendar keeps the month
/// on screen by itself. It opens at the selection, or at the current day.
///
/// Tab stops once in the days. The arrows move by a day or a week, Home and End go to
/// the ends of the week, Page Up and Page Down move by a month, or by a year with
/// Shift, and Enter or Space pick the day.
///
/// ```
/// # use ruxtui::{Calendar, Date, Weekday};
/// Calendar::new("due", "Due date")
///     .selected(Date::new(2026, 12, 29))
///     .earliest(Date::today())
///     .disabled_days(|date| date.weekday() == Weekday::Sunday)
///     .on_change(|date, _window, _cx| println!("{date}"));
/// ```
///
/// A range starts with one day and gets its end with the next pick:
///
/// ```
/// # use ruxtui::{Calendar, DateRange};
/// # let stay: Option<DateRange> = None;
/// Calendar::new("stay", "Stay")
///     .selected_range(stay)
///     .on_range_change(|range, _window, _cx| {
///         if let Some(end) = range.end {
///             println!("{} to {end}", range.start);
///         }
///     });
/// ```
#[derive(IntoElement)]
pub struct Calendar {
    id: ElementId,
    label: SharedString,
    pub(super) selection: Selection,
    today: Option<Date>,
    earliest: Option<Date>,
    latest: Option<Date>,
    disabled_days: Option<DayFilter>,
    first_weekday: Weekday,
    names: CalendarNames,
    disabled: bool,
    on_change: Option<ChangeHandler>,
    on_range_change: Option<RangeHandler>,
    on_complete: Option<CompleteHandler>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Selection {
    Day(Option<Date>),
    Range(Option<DateRange>),
}

impl Selection {
    /// First and last selected days.
    fn ends(self) -> Option<(Date, Date)> {
        match self {
            Self::Day(day) => day.map(|day| (day, day)),
            Self::Range(range) => {
                range.map(|range| (range.start, range.end.unwrap_or(range.start)))
            }
        }
    }
}

impl Calendar {
    /// Creates a calendar without a selection. Screen readers announce `label`. The
    /// `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            selection: Selection::Day(None),
            today: None,
            earliest: None,
            latest: None,
            disabled_days: None,
            first_weekday: Weekday::Sunday,
            names: CalendarNames::default(),
            disabled: false,
            on_change: None,
            on_range_change: None,
            on_complete: None,
        }
    }

    /// Sets the selected day.
    pub fn selected(mut self, date: Option<Date>) -> Self {
        self.selection = Selection::Day(date);
        self
    }

    /// Makes the calendar pick a range, and sets the selected one.
    pub fn selected_range(mut self, range: Option<DateRange>) -> Self {
        self.selection = Selection::Range(range);
        self
    }

    /// Sets the day marked as the current one. By default it is [`Date::today`].
    pub fn today(mut self, date: Date) -> Self {
        self.today = Some(date);
        self
    }

    /// Sets the first day the user can pick.
    pub fn earliest(mut self, date: Date) -> Self {
        self.earliest = Some(date);
        self
    }

    /// Sets the last day the user can pick.
    pub fn latest(mut self, date: Date) -> Self {
        self.latest = Some(date);
        self
    }

    /// Disables the days for which `filter` returns `true`. A range can still go over
    /// them.
    pub fn disabled_days(mut self, filter: impl Fn(&Date) -> bool + 'static) -> Self {
        self.disabled_days = Some(Box::new(filter));
        self
    }

    /// Sets the day in the first column. By default it is Sunday.
    pub fn first_weekday(mut self, weekday: Weekday) -> Self {
        self.first_weekday = weekday;
        self
    }

    /// Replaces the English names.
    pub fn names(mut self, names: CalendarNames) -> Self {
        self.names = names;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the day the user picked.
    pub fn on_change(mut self, handler: impl Fn(&Date, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    /// Called with the new range after each pick. It has no end after the first one.
    pub fn on_range_change(
        mut self,
        handler: impl Fn(&DateRange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_range_change = Some(Box::new(handler));
        self
    }

    /// Prepares the calendar for a popup that closes in `on_complete`. It runs after a
    /// pick that leaves nothing else to pick, even if the day was already selected. The
    /// days take the focus when they appear, and every month has six weeks, so that the
    /// popup keeps its size.
    pub(super) fn in_popup(
        mut self,
        on_complete: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_complete = Some(Box::new(on_complete));
        self
    }
}

struct State {
    /// Day the keyboard is on. Its month is the one on screen.
    active: Date,
    /// Selection of the last frame, to notice when the caller changes it.
    selection: Selection,
}

/// What the event handlers need.
struct Behavior {
    state: Entity<State>,
    focus: FocusHandle,
    selection: Selection,
    earliest: Option<Date>,
    latest: Option<Date>,
    disabled_days: Option<DayFilter>,
    first_weekday: Weekday,
    disabled: bool,
    on_change: Option<ChangeHandler>,
    on_range_change: Option<RangeHandler>,
    on_complete: Option<CompleteHandler>,
}

impl Behavior {
    /// Closest day within the limits.
    fn limit(&self, date: Date) -> Date {
        let date = self.earliest.map_or(date, |earliest| date.max(earliest));
        self.latest.map_or(date, |latest| date.min(latest))
    }

    fn can_pick(&self, date: Date) -> bool {
        !self.disabled
            && self.limit(date) == date
            && !self
                .disabled_days
                .as_ref()
                .is_some_and(|is_disabled| is_disabled(&date))
    }

    /// Whether the month `step` months away from `date` has a day within the limits.
    fn has_month(&self, date: Date, step: i32) -> bool {
        let month = date.first_of_month().add_months(step);
        !month.is_same_month(date) && self.limit(month).is_same_month(month)
    }

    fn move_to(&self, date: Date, cx: &mut App) {
        let date = self.limit(date);
        self.state.update(cx, |state, cx| {
            state.active = date;
            cx.notify();
        });
    }

    fn turn_month(&self, step: i32, window: &mut Window, cx: &mut App) {
        let date = self.limit(self.state.read(cx).active.add_months(step));
        self.move_to(date, cx);
        if !self.has_month(date, step) {
            // The button is about to be disabled, which would lose the focus.
            window.focus(&self.focus, cx);
        }
    }

    fn pick(&self, date: Date, window: &mut Window, cx: &mut App) {
        if !self.can_pick(date) {
            return;
        }
        self.move_to(date, cx);
        let is_complete = match self.selection {
            Selection::Day(selected) => {
                if let Some(on_change) = &self.on_change
                    && selected != Some(date)
                {
                    on_change(&date, window, cx);
                }
                true
            }
            Selection::Range(range) => {
                let range = DateRange::pick(range, date);
                if let Some(on_range_change) = &self.on_range_change {
                    on_range_change(&range, window, cx);
                }
                range.end.is_some()
            }
        };
        if is_complete && let Some(on_complete) = &self.on_complete {
            on_complete(window, cx);
        }
    }

    fn on_key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        let mut modifiers = keystroke.modifiers;
        let shift = std::mem::take(&mut modifiers.shift);
        if modifiers.modified() {
            return;
        }
        let active = self.state.read(cx).active;
        let week = active.start_of_week(self.first_weekday);
        let date = match (shift, keystroke.key.as_str()) {
            (false, "left") => active.add_days(-1),
            (false, "right") => active.add_days(1),
            (false, "up") => active.add_days(-7),
            (false, "down") => active.add_days(7),
            (false, "home") => week,
            (false, "end") => week.add_days(6),
            (false, "pageup") => active.add_months(-1),
            (false, "pagedown") => active.add_months(1),
            (true, "pageup") => active.add_months(-12),
            (true, "pagedown") => active.add_months(12),
            (false, "enter" | "space") => {
                // A key held down would start and close ranges over and over.
                if !event.is_held {
                    self.pick(active, window, cx);
                }
                return cx.stop_propagation();
            }
            _ => return,
        };
        self.move_to(date, cx);
        cx.stop_propagation();
    }
}

/// What the parts of the grid need to draw themselves.
struct Month {
    behavior: Rc<Behavior>,
    names: CalendarNames,
    active: Date,
    today: Date,
    focus_visible: bool,
}

impl Month {
    fn turn_button(
        &self,
        id: ElementId,
        label: SharedString,
        icon: IconName,
        step: i32,
    ) -> impl IntoElement {
        let behavior = self.behavior.clone();
        let disabled = behavior.disabled || !behavior.has_month(self.active, step);
        let selector = if step < 0 { "previous" } else { "next" };
        div()
            .debug_selector(move || format!("ruxtui-calendar-{selector}"))
            .child(
                Button::icon_only(id, label, icon)
                    .variant(ButtonVariant::Ghost)
                    .w(ControlSize::Sm.height())
                    .h(ControlSize::Sm.height())
                    .disabled(disabled)
                    .on_click(move |_, window, cx| behavior.turn_month(step, window, cx)),
            )
    }

    fn weekdays(&self, cx: &App) -> impl IntoElement {
        let first = self.behavior.first_weekday as usize;
        div()
            .id("weekdays")
            .role(Role::Row)
            .flex()
            .text_token(text::SM)
            .text_color(cx.theme().colors.muted_foreground)
            .children((0..DAYS_IN_WEEK).map(|column| {
                let weekday = (first + column) % DAYS_IN_WEEK;
                div()
                    .id(column)
                    .role(Role::ColumnHeader)
                    .aria_label(self.names.weekdays[weekday].clone())
                    .flex()
                    .flex_none()
                    .justify_center()
                    .w(ControlSize::Sm.height())
                    .child(self.names.short_weekdays[weekday].clone())
            }))
    }

    fn weeks(&self, cx: &App) -> Vec<AnyElement> {
        let first_weekday = self.behavior.first_weekday;
        let first = self.active.first_of_month().start_of_week(first_weekday);
        let last = self.active.last_of_month().start_of_week(first_weekday);
        let mut starts: Vec<_> = (0..6)
            .map(|week| first.add_days(week * DAYS_IN_WEEK as i32))
            .take_while(|start| self.behavior.on_complete.is_some() || *start <= last)
            .collect();
        // Adding days repeats the last date that exists.
        starts.dedup();
        starts
            .into_iter()
            .enumerate()
            .map(|(index, start)| self.week(index, start, cx).into_any_element())
            .collect()
    }

    fn week(&self, index: usize, start: Date, cx: &App) -> impl IntoElement {
        let mut days: Vec<_> = (0..DAYS_IN_WEEK as i32)
            .map(|column| start.add_days(column))
            .collect();
        days.dedup();
        let focused = days
            .iter()
            .position(|date| self.focus_visible && *date == self.active);
        let theme = cx.theme();
        let cell = ControlSize::Sm.height();
        div()
            .id(("week", index))
            .role(Role::Row)
            .relative()
            .flex()
            .children(
                days.into_iter()
                    .enumerate()
                    .map(|(column, date)| self.day(column, date, cx)),
            )
            // Last in the row, or the next day would cover part of it.
            .when_some(focused, |this, column| {
                this.child(
                    div()
                        .debug_selector(|| "ruxtui-calendar-focus".into())
                        .absolute()
                        .top_0()
                        .left(cell * column as f32)
                        .size(cell)
                        .rounded(theme.radius_sm())
                        .border_1()
                        .border_color(theme.colors.ring)
                        .child(focus::ring(
                            theme.colors.ring.opacity(0.5),
                            theme.radius_sm(),
                        )),
                )
            })
    }

    fn day(&self, column: usize, date: Date, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let radius = theme.radius_sm();
        let ends = self.behavior.selection.ends();
        let is_end = ends.is_some_and(|(start, end)| date == start || date == end);
        let band = ends.filter(|(start, end)| start < end && (*start..=*end).contains(&date));
        let is_selected = is_end || band.is_some();
        let is_today = date == self.today;
        let is_outside = !date.is_same_month(self.active);
        let can_pick = self.behavior.can_pick(date);

        let (fill, foreground) = if is_end {
            (colors.primary, colors.primary_foreground)
        } else {
            let on_muted = is_today || band.is_some();
            let fill = if is_today && band.is_none() {
                colors.muted
            } else {
                transparent_black()
            };
            let foreground = match (is_outside, on_muted) {
                (false, _) => colors.foreground,
                (true, false) => colors.muted_foreground,
                // `muted_foreground` misses WCAG AA on `muted` in the light theme.
                (true, true) => colors.foreground.opacity(0.6),
            };
            (fill, foreground)
        };
        let hover = colors.muted.opacity(if theme.is_dark() { 0.5 } else { 1. });
        let description = [
            (is_today, &self.names.today),
            (!can_pick, &self.names.unavailable),
        ]
        .into_iter()
        .filter(|(applies, _)| *applies)
        .map(|(_, text)| text.as_ref())
        .collect::<Vec<_>>()
        .join(", ");
        let behavior = self.behavior.clone();

        div()
            // By date, so that screen readers notice a new month.
            .id(SharedString::from(date.to_string()))
            .role(Role::GridCell)
            .aria_label(self.names.date(date))
            .aria_selected(is_selected)
            .when(!description.is_empty(), |this| {
                this.aria_description(description)
            })
            .when(date == self.active, |this| this.aria_active_descendant())
            .debug_selector(move || format!("ruxtui-day-{date}"))
            .flex_none()
            .size(ControlSize::Sm.height())
            .when_some(band, |this, (start, end)| {
                let corner = |is_round| if is_round { radius } else { px(0.) };
                this.bg(colors.muted)
                    .rounded_l(corner(date == start || column == 0))
                    .rounded_r(corner(date == end || column == DAYS_IN_WEEK - 1))
            })
            .map(|this| {
                if can_pick {
                    this.cursor_pointer()
                        .on_click(move |_, window, cx| behavior.pick(date, window, cx))
                } else {
                    this.cursor(CursorStyle::OperationNotAllowed)
                }
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size_full()
                    .rounded(radius)
                    .bg(fill)
                    .text_color(foreground)
                    .when(!can_pick, |this| this.opacity(0.5))
                    .when(can_pick && !is_selected && !is_today, |this| {
                        this.hover(|style| style.bg(hover))
                    })
                    .child(date.day().to_string()),
            )
    }
}

impl RenderOnce for Calendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let today = self.today.unwrap_or_else(Date::today);
        let selection = self.selection;
        let state = window.use_keyed_state((self.id.clone(), "month"), cx, |window, cx| {
            if self.on_complete.is_some() {
                let focus = focus.clone();
                // After the popup, which gives the focus to its first control.
                window.defer(cx, move |window, cx| {
                    window.focus(&focus, cx);
                    focus::reveal(window, cx);
                });
            }
            State {
                active: selection.ends().map_or(today, |(start, _)| start),
                selection,
            }
        });
        let behavior = Rc::new(Behavior {
            state: state.clone(),
            focus: focus.clone(),
            selection,
            earliest: self.earliest,
            latest: self.latest,
            disabled_days: self.disabled_days,
            first_weekday: self.first_weekday,
            disabled: self.disabled,
            on_change: self.on_change,
            on_range_change: self.on_range_change,
            on_complete: self.on_complete,
        });
        let active = state.update(cx, |state, _| {
            if state.selection != selection {
                state.selection = selection;
                if let Some((start, end)) = selection.ends()
                    && state.active != start
                    && state.active != end
                {
                    state.active = start;
                }
            }
            state.active = behavior.limit(state.active);
            state.active
        });
        let month = Month {
            behavior: behavior.clone(),
            names: self.names,
            active,
            today,
            focus_visible: !self.disabled && focus::is_visible(&focus, window),
        };
        let title = month.names.month(active);

        let header = div()
            .flex()
            .items_center()
            .child(month.turn_button(
                (self.id.clone(), "previous").into(),
                month.names.previous_month.clone(),
                IconName::ChevronLeft,
                -1,
            ))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .justify_center()
                    .font_weight(weight::MEDIUM)
                    .when(self.disabled, |this| this.opacity(0.5))
                    .child(title.clone()),
            )
            .child(month.turn_button(
                (self.id.clone(), "next").into(),
                month.names.next_month.clone(),
                IconName::ChevronRight,
                1,
            ));
        let grid = div()
            .id("days")
            .role(Role::Grid)
            .aria_label(title)
            .flex()
            .flex_col()
            .gap(space::SM)
            .when(!self.disabled, |this| {
                focus::track(this, &focus, cx)
                    .on_key_down(move |event, window, cx| behavior.on_key_down(event, window, cx))
            })
            .child(month.weekdays(cx))
            .children(month.weeks(cx));

        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .flex_none()
            .gap(space::LG)
            .w(ControlSize::Sm.height() * DAYS_IN_WEEK as f32 + space::SM * 2.)
            .p(space::SM)
            .text_token(text::BASE)
            .child(header)
            .child(grid)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{click, draw, measure, press};

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).unwrap()
    }

    fn calendar() -> Calendar {
        Calendar::new("date", "Date").today(date(2026, 12, 29))
    }

    /// Every day the calendar reported, the last being the selected one.
    type Changes = Rc<RefCell<Vec<Date>>>;

    fn open(
        cx: &mut TestAppContext,
        configure: impl Fn(Calendar) -> Calendar + 'static,
    ) -> (Changes, &mut VisualTestContext) {
        let changes = Changes::default();
        let log = changes.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            let selected = log.borrow().last().copied();
            configure(calendar().selected(selected)).on_change(move |date, window, _| {
                log.borrow_mut().push(*date);
                window.refresh();
            })
        });
        (changes, cx)
    }

    type Ranges = Rc<RefCell<Vec<DateRange>>>;

    fn open_range(cx: &mut TestAppContext) -> (Ranges, &mut VisualTestContext) {
        let changes = Ranges::default();
        let log = changes.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            let selected = log.borrow().last().copied();
            calendar()
                .selected_range(selected)
                .on_range_change(move |range, window, _| {
                    log.borrow_mut().push(*range);
                    window.refresh();
                })
        });
        (changes, cx)
    }

    /// Everything screen readers get.
    fn announced(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    fn focused_day(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        cx.debug_bounds("ruxtui-calendar-focus")
    }

    #[gpui::test]
    fn matches_the_measurements_of_shadcn(cx: &mut TestAppContext) {
        let cx = draw(cx, calendar);
        // Five weeks: padding, header, gap, weekdays, then 28px days 8px apart.
        assert_eq!(measure(cx), (212., 16. + 28. + 16. + 18. + 5. * 36.));
        let day = cx.debug_bounds("ruxtui-day-2026-12-29").unwrap();
        assert_eq!((day.size.width, day.size.height), (px(28.), px(28.)));
    }

    #[gpui::test]
    fn shows_the_weeks_that_touch_the_month(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |calendar| calendar);
        assert!(cx.debug_bounds("ruxtui-day-2026-11-29").is_some());
        assert!(cx.debug_bounds("ruxtui-day-2026-11-28").is_none());
        assert!(cx.debug_bounds("ruxtui-day-2027-01-02").is_some());
        assert!(cx.debug_bounds("ruxtui-day-2027-01-03").is_none());
    }

    #[gpui::test]
    fn the_week_can_start_on_another_day(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |calendar| calendar.first_weekday(Weekday::Monday));
        assert!(cx.debug_bounds("ruxtui-day-2026-11-29").is_none());
        let monday = cx.debug_bounds("ruxtui-day-2026-12-28").unwrap();
        let sunday = cx.debug_bounds("ruxtui-day-2027-01-03").unwrap();
        assert_eq!(monday.top(), sunday.top());
        assert_eq!(sunday.left() - monday.left(), px(6. * 28.));
        press(cx, "tab tab tab home enter end enter");
        assert_eq!(*changes.borrow(), [date(2026, 12, 28), date(2027, 1, 3)]);
    }

    #[gpui::test]
    fn a_click_picks_once(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |calendar| calendar);
        click(cx, "ruxtui-day-2026-12-10");
        click(cx, "ruxtui-day-2026-12-10");
        assert_eq!(*changes.borrow(), [date(2026, 12, 10)]);
    }

    #[gpui::test]
    fn a_click_on_a_day_of_another_month_goes_there(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |calendar| calendar);
        click(cx, "ruxtui-day-2027-01-02");
        assert_eq!(*changes.borrow(), [date(2027, 1, 2)]);
        assert!(cx.debug_bounds("ruxtui-day-2027-01-31").is_some());
    }

    #[gpui::test]
    fn keys_move_through_the_days(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |calendar| calendar);
        press(cx, "tab tab tab");
        for (key, expected) in [
            ("left", date(2026, 12, 28)),
            ("right", date(2026, 12, 29)),
            ("down", date(2027, 1, 5)),
            ("up", date(2026, 12, 29)),
            ("home", date(2026, 12, 27)),
            ("end", date(2027, 1, 2)),
            ("pageup", date(2026, 12, 2)),
            ("pagedown", date(2027, 1, 2)),
            ("shift-pagedown", date(2028, 1, 2)),
            ("shift-pageup", date(2027, 1, 2)),
        ] {
            press(cx, key);
            press(cx, "enter");
            assert_eq!(changes.borrow().last(), Some(&expected), "{key}");
        }
        press(cx, "right space");
        assert_eq!(changes.borrow().last(), Some(&date(2027, 1, 3)));

        let count = changes.borrow().len();
        press(cx, "ctrl-left shift-left a enter");
        assert_eq!(changes.borrow().len(), count);
    }

    #[gpui::test]
    fn the_days_are_one_tab_stop(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |calendar| calendar);
        press(cx, "tab tab");
        assert!(focused_day(cx).is_none());
        press(cx, "tab");
        let day = cx.debug_bounds("ruxtui-day-2026-12-29");
        assert_eq!(focused_day(cx), day);
        press(cx, "tab");
        assert!(focused_day(cx).is_none());
    }

    #[gpui::test]
    fn buttons_turn_the_month(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |calendar| calendar);
        click(cx, "ruxtui-calendar-next");
        assert!(cx.debug_bounds("ruxtui-day-2027-01-15").is_some());
        click(cx, "ruxtui-calendar-previous");
        click(cx, "ruxtui-calendar-previous");
        assert!(cx.debug_bounds("ruxtui-day-2026-11-15").is_some());
        assert!(changes.borrow().is_empty());
    }

    #[gpui::test]
    fn stays_within_the_limits(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |calendar| {
            calendar
                .earliest(date(2026, 12, 10))
                .latest(date(2027, 1, 5))
        });
        click(cx, "ruxtui-day-2026-12-09");
        click(cx, "ruxtui-calendar-previous");
        assert!(changes.borrow().is_empty());
        assert!(cx.debug_bounds("ruxtui-day-2026-12-15").is_some());

        click(cx, "ruxtui-day-2026-12-10");
        press(
            cx,
            "left enter pagedown enter down enter shift-pageup enter",
        );
        let expected = [date(2026, 12, 10), date(2027, 1, 5), date(2026, 12, 10)];
        assert_eq!(*changes.borrow(), expected);
    }

    #[gpui::test]
    fn opens_within_the_limits(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |calendar| calendar.latest(date(2026, 3, 31)));
        assert!(cx.debug_bounds("ruxtui-day-2026-03-15").is_some());
    }

    #[gpui::test]
    fn reaching_the_last_month_keeps_the_focus(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |calendar| calendar.latest(date(2027, 2, 10)));
        press(cx, "tab tab enter");
        assert!(focused_day(cx).is_none());
        press(cx, "enter");
        assert_eq!(focused_day(cx), cx.debug_bounds("ruxtui-day-2027-02-10"));
    }

    #[gpui::test]
    fn disabled_days_take_the_focus_but_are_not_picked(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |calendar| {
            calendar.disabled_days(|date| date.weekday() == Weekday::Wednesday)
        });
        click(cx, "ruxtui-day-2026-12-30");
        press(cx, "tab tab tab right enter");
        assert_eq!(focused_day(cx), cx.debug_bounds("ruxtui-day-2026-12-30"));
        assert!(changes.borrow().is_empty());
        press(cx, "right enter");
        assert_eq!(*changes.borrow(), [date(2026, 12, 31)]);
    }

    #[gpui::test]
    fn picks_a_range_in_either_direction(cx: &mut TestAppContext) {
        let (changes, cx) = open_range(cx);
        click(cx, "ruxtui-day-2026-12-18");
        click(cx, "ruxtui-day-2026-12-08");
        press(cx, "enter");
        let range = |start, end: Option<u8>| DateRange {
            start: date(2026, 12, start),
            end: end.map(|day| date(2026, 12, day)),
        };
        assert_eq!(
            *changes.borrow(),
            [range(18, None), range(8, Some(18)), range(8, None)]
        );
    }

    #[gpui::test]
    fn a_held_key_picks_once(cx: &mut TestAppContext) {
        let (changes, cx) = open_range(cx);
        press(cx, "tab tab tab");
        for is_held in [false, true, true] {
            cx.simulate_event(KeyDownEvent {
                keystroke: gpui::Keystroke::parse("enter").unwrap(),
                is_held,
                prefer_character_input: false,
            });
        }
        assert_eq!(changes.borrow().len(), 1);
    }

    #[gpui::test]
    fn follows_a_selection_changed_by_the_caller(cx: &mut TestAppContext) {
        let selected = Rc::new(RefCell::new(None));
        let state = selected.clone();
        let cx = draw(cx, move || calendar().selected(*state.borrow()));
        for (value, visible) in [
            (Some(date(2025, 5, 20)), "ruxtui-day-2025-05-20"),
            (None, "ruxtui-day-2025-05-20"),
            (Some(date(2026, 8, 3)), "ruxtui-day-2026-08-03"),
        ] {
            *selected.borrow_mut() = value;
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            assert!(cx.debug_bounds(visible).is_some(), "{visible}");
        }
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |calendar| calendar.disabled(true));
        click(cx, "ruxtui-day-2026-12-10");
        click(cx, "ruxtui-calendar-next");
        press(cx, "tab right enter");
        assert!(changes.borrow().is_empty());
        assert!(focused_day(cx).is_none());
        assert!(cx.debug_bounds("ruxtui-day-2026-12-29").is_some());
    }

    #[gpui::test]
    fn draws_the_last_month_that_exists(cx: &mut TestAppContext) {
        let (changes, cx) = open(cx, |calendar| calendar.today(date(9999, 12, 31)));
        click(cx, "ruxtui-calendar-next");
        press(cx, "tab tab right pagedown enter");
        assert_eq!(*changes.borrow(), [date(9999, 12, 31)]);
        announced(cx);
    }

    #[gpui::test]
    fn draws_in_the_dark_theme(cx: &mut TestAppContext) {
        let (changes, cx) = open_range(cx);
        cx.update(|_, cx| crate::Theme::dark().apply(cx));
        click(cx, "ruxtui-day-2026-12-31");
        click(cx, "ruxtui-day-2026-12-20");
        assert_eq!(changes.borrow().len(), 2);
    }

    #[gpui::test]
    fn announces_the_grid_and_full_dates(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |calendar| calendar.latest(date(2026, 12, 29)));
        press(cx, "tab tab");
        let tree = announced(cx);
        for text in [
            "\"Date\"",
            "December 2026",
            "Previous month",
            "Next month",
            "Wednesday\"",
            "Tuesday, 29 December 2026",
            "\"Today\"",
            "\"Unavailable\"",
        ] {
            assert!(tree.contains(text), "{text}");
        }
        assert!(!tree.contains("\"active_descendant_focus\": null"));
    }

    #[test]
    fn formats_follow_the_names() {
        let mut names = CalendarNames::default();
        let day = date(2026, 12, 29);
        assert_eq!(names.month(day), "December 2026");
        assert_eq!(names.date(day), "Tuesday, 29 December 2026");
        names.months[11] = "dezembro".into();
        names.weekdays[2] = "terça-feira".into();
        names.date_format = "{weekday}, {day} de {month} de {year}".into();
        assert_eq!(names.date(day), "terça-feira, 29 de dezembro de 2026");
    }
}
