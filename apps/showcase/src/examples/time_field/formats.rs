use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Field, Time, TimeField};

pub struct Example {
    alarm: Option<Time>,
    start: Option<Time>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            alarm: Time::new(6, 45, 0),
            start: None,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .max_w(px(240.))
            .child(
                Field::new("alarm-field", "Alarm").child(
                    TimeField::new("alarm", "Alarm")
                        .twelve_hours(true)
                        .value(self.alarm)
                        .on_change(cx.listener(|this, time, _, cx| {
                            this.alarm = *time;
                            cx.notify();
                        })),
                ),
            )
            .child(
                Field::new("start-field", "Start of the clip").child(
                    TimeField::new("start", "Start of the clip")
                        .seconds(true)
                        .value(self.start)
                        .on_change(cx.listener(|this, time, _, cx| {
                            this.start = *time;
                            cx.notify();
                        })),
                ),
            )
            .child(
                Field::new("backup-field", "Backup").disabled(true).child(
                    TimeField::new("backup", "Backup")
                        .value(Time::new(3, 0, 0))
                        .disabled(true),
                ),
            )
    }
}
