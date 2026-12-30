use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::DescriptionList;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .max_w(px(400.))
            .child(DescriptionList::new("order", "Order").items([
                ("Number", "1042"),
                ("Client", "Acme"),
                ("Status", "Paid"),
                (
                    "Delivery",
                    "Leave it with the neighbor on the second floor.",
                ),
            ]))
    }
}
