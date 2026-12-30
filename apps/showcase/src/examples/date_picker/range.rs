use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{DatePicker, DateRange};

#[derive(Default)]
pub struct Example {
    stay: Option<DateRange>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(240.)).child(
            DatePicker::new("stay", "Stay")
                .placeholder("Pick the first and last day")
                .selected_range(self.stay)
                .on_range_change(cx.listener(|this, range: &DateRange, _, cx| {
                    this.stay = Some(*range);
                    cx.notify();
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use ruxtui::Date;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn two_picks_make_a_range(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab enter enter down enter");
        let stay = example.read_with(cx, |example, _| example.stay).unwrap();
        let today = Date::today();
        assert_eq!((stay.start, stay.end), (today, Some(today.add_days(7))));
    }
}
