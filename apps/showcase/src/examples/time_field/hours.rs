use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Field, Time, TimeField};

pub struct Example {
    opens: Option<Time>,
    closes: Option<Time>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            opens: Time::new(9, 0, 0),
            closes: Time::new(17, 30, 0),
        }
    }
}

impl Example {
    fn error(&self) -> Option<&'static str> {
        let (opens, closes) = (self.opens?, self.closes?);
        (closes <= opens).then_some("Closing comes after opening.")
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = self.error();
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .max_w(px(240.))
            .child(
                Field::new("opens-field", "Opens").child(
                    TimeField::new("opens", "Opens")
                        .value(self.opens)
                        .on_change(cx.listener(|this, time, _, cx| {
                            this.opens = *time;
                            cx.notify();
                        })),
                ),
            )
            .child(
                Field::new("closes-field", "Closes").error(error).child(
                    TimeField::new("closes", "Closes")
                        .value(self.closes)
                        .invalid(error.is_some())
                        .on_change(cx.listener(|this, time, _, cx| {
                            this.closes = *time;
                            cx.notify();
                        })),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn closing_before_opening_is_an_error(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab tab 0 8");
        assert_eq!(
            example.read_with(cx, |example, _| example.closes),
            Time::new(8, 30, 0)
        );
        assert!(example.read_with(cx, |example, _| example.error().is_some()));
        cx.simulate_keystrokes("backspace");
        assert!(example.read_with(cx, |example, _| example.error().is_none()));
    }
}
