use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{CalendarNames, Date, DatePicker};

#[derive(Default)]
pub struct Example {
    due: Option<Date>,
}

fn long_date(date: &Date) -> String {
    let months = CalendarNames::default().months;
    let month = &months[usize::from(date.month()) - 1];
    format!("{month} {}, {}", date.day(), date.year())
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(212.)).child(
            DatePicker::new("due", "Due date")
                .placeholder("Pick a date")
                .selected(self.due)
                .earliest(Date::today())
                .format(long_date)
                .on_change(cx.listener(|this, date: &Date, _, cx| {
                    this.due = Some(*date);
                    cx.notify();
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_keyboard_picks_a_day(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab enter down enter");
        let due = example.read_with(cx, |example, _| example.due);
        assert_eq!(due, Some(Date::today().add_days(7)));
    }

    #[test]
    fn writes_the_month_in_full() {
        let date = Date::new(2026, 12, 29).unwrap();
        assert_eq!(long_date(&date), "December 29, 2026");
    }
}
