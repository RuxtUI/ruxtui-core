use gpui::{Context, IntoElement, Render, Window};
use ruxtui::{Calendar, Date, Weekday};

#[derive(Default)]
pub struct Example {
    due: Option<Date>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Calendar::new("due", "Due date")
            .selected(self.due)
            .earliest(Date::today())
            .first_weekday(Weekday::Monday)
            .on_change(cx.listener(|this, date: &Date, _, cx| {
                this.due = Some(*date);
                cx.notify();
            }))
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
        // The button of the previous month is disabled, so the days are the second stop.
        cx.simulate_keystrokes("tab tab down enter");
        let due = example.read_with(cx, |example, _| example.due);
        assert_eq!(due, Some(Date::today().add_days(7)));
    }
}
