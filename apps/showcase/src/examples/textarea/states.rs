use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Field, Textarea};

pub struct Example {
    reason: Entity<Textarea>,
    notes: Entity<Textarea>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            reason: cx.new(|cx| {
                Textarea::new("Reason", cx)
                    .default_value("Too slow")
                    .invalid(true)
            }),
            notes: cx.new(|cx| {
                Textarea::new("Notes", cx)
                    .default_value("Closed by the owner.")
                    .disabled(true)
            }),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .max_w(px(320.))
            .child(
                Field::new("reason", "Reason")
                    .error(Some("Write at least 20 characters"))
                    .child(self.reason.clone()),
            )
            .child(
                Field::new("notes", "Notes")
                    .disabled(true)
                    .child(self.notes.clone()),
            )
    }
}
