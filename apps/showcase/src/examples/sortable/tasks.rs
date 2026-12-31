use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Badge, BadgeVariant, Sortable, SortableItem, SortableMove};

pub struct Example {
    tasks: Vec<(&'static str, &'static str)>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            tasks: vec![
                ("Draw the icon", "Design"),
                ("Write the guide", "Docs"),
                ("Fix the import of files", "Bug"),
                ("Translate the menus", "Text"),
            ],
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(380.)).child(
            Sortable::new("tasks", "Tasks, by priority")
                .items(self.tasks.iter().map(|(title, kind)| {
                    SortableItem::new(*title, *title)
                        .child(Badge::new(*kind).variant(BadgeVariant::Secondary))
                }))
                .on_move(cx.listener(|this, change: &SortableMove, _, cx| {
                    let task = this.tasks.remove(change.from);
                    this.tasks.insert(change.to, task);
                    cx.notify();
                })),
        )
    }
}
