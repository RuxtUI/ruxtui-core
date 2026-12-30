use std::fmt;

use jiff::{Span, Zoned, civil};

/// Largest spans jiff takes. It panics on more.
const MAX_DAYS: i32 = 7_304_484;
const MAX_MONTHS: i32 = 239_976;

/// Day of the Gregorian calendar, without time or time zone.
///
/// The arithmetic stops at the years -9999 and 9999.
///
/// ```
/// # use ruxtui::{Date, Weekday};
/// let date = Date::new(2026, 12, 29).unwrap();
/// assert_eq!(date.weekday(), Weekday::Tuesday);
/// assert_eq!(date.add_days(3), Date::new(2027, 1, 1).unwrap());
/// assert_eq!(date.to_string(), "2026-12-29");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date(civil::Date);

impl Date {
    /// Creates a date, or returns `None` if it does not exist, like 30 February.
    /// Months and days count from 1.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        civil::Date::new(
            year.try_into().ok()?,
            month.try_into().ok()?,
            day.try_into().ok()?,
        )
        .ok()
        .map(Self)
    }

    /// Current day in the time zone of the system or the browser. It is the day in
    /// UTC if the time zone is unknown.
    pub fn today() -> Self {
        Self(Zoned::now().date())
    }

    /// Year.
    pub fn year(self) -> i32 {
        self.0.year().into()
    }

    /// Month, from 1 to 12.
    pub fn month(self) -> u8 {
        self.0.month().unsigned_abs()
    }

    /// Day of the month, from 1 to 31.
    pub fn day(self) -> u8 {
        self.0.day().unsigned_abs()
    }

    /// Day of the week.
    pub fn weekday(self) -> Weekday {
        Weekday::ALL[self.0.weekday().to_sunday_zero_offset().unsigned_abs() as usize]
    }

    /// Moves by a number of days, back if it is negative.
    pub fn add_days(self, days: i32) -> Self {
        let days = days.clamp(-MAX_DAYS, MAX_DAYS);
        Self(self.0.saturating_add(Span::new().days(days)))
    }

    /// Moves by a number of months, back if it is negative. It keeps the day, or
    /// takes the last one of a shorter month: 31 January plus a month is 28 or 29
    /// February.
    pub fn add_months(self, months: i32) -> Self {
        let months = months.clamp(-MAX_MONTHS, MAX_MONTHS);
        Self(self.0.saturating_add(Span::new().months(months)))
    }

    pub(super) fn first_of_month(self) -> Self {
        Self(self.0.first_of_month())
    }

    pub(super) fn last_of_month(self) -> Self {
        Self(self.0.last_of_month())
    }

    pub(super) fn is_same_month(self, other: Self) -> bool {
        self.first_of_month() == other.first_of_month()
    }

    pub(super) fn start_of_week(self, first_day: Weekday) -> Self {
        let days = (self.weekday() as i32 - first_day as i32).rem_euclid(7);
        self.add_days(-days)
    }
}

/// Writes the date as `2026-12-29`.
impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weekday {
    /// Sunday.
    Sunday,
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
}

impl Weekday {
    const ALL: [Self; 7] = [
        Self::Sunday,
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
    ];
}

/// Range of dates picked in a [`Calendar`](super::Calendar). Both ends belong to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DateRange {
    /// First day.
    pub start: Date,
    /// Last day, or `None` while the user has only picked the first one.
    pub end: Option<Date>,
}

impl DateRange {
    /// Whether the date is in the range. Without an end, only the first day is.
    pub fn contains(&self, date: Date) -> bool {
        (self.start..=self.end.unwrap_or(self.start)).contains(&date)
    }

    /// Range after the user picks `date`: the second pick closes an open range, in
    /// either direction, and any other pick starts a new one.
    pub(super) fn pick(current: Option<Self>, date: Date) -> Self {
        match current {
            Some(Self { start, end: None }) => Self {
                start: start.min(date),
                end: Some(start.max(date)),
            },
            _ => Self {
                start: date,
                end: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).unwrap()
    }

    #[test]
    fn refuses_days_that_do_not_exist() {
        for (year, month, day) in [
            (2026, 2, 29),
            (1900, 2, 29),
            (2026, 4, 31),
            (2026, 0, 1),
            (2026, 13, 1),
            (2026, 1, 0),
            (2026, 1, 255),
            (2026, 255, 1),
            (10_000, 1, 1),
            (100_000, 1, 1),
        ] {
            assert_eq!(Date::new(year, month, day), None, "{year}-{month}-{day}");
        }
        assert!(Date::new(2028, 2, 29).is_some());
        assert!(Date::new(2000, 2, 29).is_some());
    }

    #[test]
    fn reads_its_parts() {
        let date = date(2026, 12, 29);
        assert_eq!((date.year(), date.month(), date.day()), (2026, 12, 29));
        assert_eq!(date.to_string(), "2026-12-29");
    }

    #[test]
    fn knows_the_weekday() {
        assert_eq!(date(2026, 12, 29).weekday(), Weekday::Tuesday);
        assert_eq!(date(2000, 2, 29).weekday(), Weekday::Tuesday);
        assert_eq!(date(1970, 1, 1).weekday(), Weekday::Thursday);
        let sunday = date(2026, 12, 27);
        for (offset, weekday) in Weekday::ALL.into_iter().enumerate() {
            assert_eq!(sunday.add_days(offset as i32).weekday(), weekday);
        }
    }

    #[test]
    fn adds_days_across_months_and_years() {
        assert_eq!(date(2026, 12, 31).add_days(1), date(2027, 1, 1));
        assert_eq!(date(2028, 2, 28).add_days(1), date(2028, 2, 29));
        assert_eq!(date(2026, 3, 1).add_days(-1), date(2026, 2, 28));
        assert_eq!(date(2026, 1, 1).add_days(365), date(2027, 1, 1));
    }

    #[test]
    fn adding_months_stops_at_the_end_of_a_shorter_month() {
        assert_eq!(date(2026, 1, 31).add_months(1), date(2026, 2, 28));
        assert_eq!(date(2028, 1, 31).add_months(1), date(2028, 2, 29));
        assert_eq!(date(2028, 2, 29).add_months(12), date(2029, 2, 28));
        assert_eq!(date(2026, 1, 15).add_months(-1), date(2025, 12, 15));
        assert_eq!(date(2026, 3, 31).add_months(-1), date(2026, 2, 28));
    }

    #[test]
    fn stops_at_the_first_and_the_last_date() {
        let (first, last) = (date(-9999, 1, 1), date(9999, 12, 31));
        assert_eq!(first.add_days(i32::MAX), last);
        assert_eq!(first.add_months(i32::MAX).year(), 9999);
        assert_eq!(last.add_months(i32::MIN).year(), -9999);
        assert_eq!(last.add_days(i32::MIN), first);
        assert_eq!(last.add_days(1), last);
        assert_eq!(last.add_months(1), last);
    }

    #[test]
    fn finds_the_start_of_the_week() {
        let tuesday = date(2026, 12, 29);
        assert_eq!(tuesday.start_of_week(Weekday::Sunday), date(2026, 12, 27));
        assert_eq!(tuesday.start_of_week(Weekday::Monday), date(2026, 12, 28));
        assert_eq!(tuesday.start_of_week(Weekday::Tuesday), tuesday);
        assert_eq!(
            tuesday.start_of_week(Weekday::Wednesday),
            date(2026, 12, 23)
        );
    }

    #[test]
    fn today_is_a_recent_date() {
        assert!(Date::today() > date(2026, 1, 1));
    }

    #[test]
    fn a_range_is_picked_in_either_direction() {
        let (early, late) = (date(2026, 12, 3), date(2026, 12, 8));
        let open = DateRange::pick(None, late);
        assert_eq!((open.start, open.end), (late, None));
        assert!(open.contains(late) && !open.contains(early));

        let closed = DateRange::pick(Some(open), early);
        assert_eq!((closed.start, closed.end), (early, Some(late)));
        assert!(closed.contains(early) && closed.contains(late.add_days(-1)));
        assert!(!closed.contains(late.add_days(1)));

        assert_eq!(DateRange::pick(Some(closed), late), open);
    }
}
