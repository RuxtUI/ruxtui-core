use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Diff, Textarea, tokens::space};

const SAVED: &str = "Buy milk\nCall Anna\nWater the plants";

pub struct Example {
    note: Entity<Textarea>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let note = cx.new(|cx| Textarea::new("Note", cx).max_rows(6));
        note.update(cx, |note, cx| {
            note.set_value("Buy milk and bread\nCall Anna\nWater the plants", cx);
        });
        cx.observe(&note, |_, _, cx| cx.notify()).detach();
        Self { note }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let note = self.note.read(cx).value().to_owned();
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .w_full()
            .max_w(px(420.))
            .child(self.note.clone())
            .child(Diff::new("note", SAVED, note).title("Not saved"))
    }
}
