use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{IconName, Item, ItemVariant};

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .max_w(px(400.))
            .children([
                Item::new("default", "Default")
                    .description("No outline and no background")
                    .icon(IconName::Inbox),
                Item::new("outline", "Outline")
                    .description("With an outline")
                    .icon(IconName::Inbox)
                    .variant(ItemVariant::Outline),
                Item::new("muted", "Muted")
                    .description("With a subtle background")
                    .icon(IconName::Inbox)
                    .variant(ItemVariant::Muted),
            ])
    }
}
