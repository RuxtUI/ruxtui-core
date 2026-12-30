use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{IconName, Input, InputGroup, Kbd};

pub struct Example {
    search: Entity<Input>,
    website: Entity<Input>,
    price: Entity<Input>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            search: cx.new(|cx| Input::new("Search", cx).placeholder("Search")),
            website: cx.new(|cx| Input::new("Website", cx).placeholder("example.com")),
            price: cx.new(|cx| Input::new("Price in dollars", cx).placeholder("0.00")),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .max_w(px(320.))
            .child(
                InputGroup::new(self.search.clone())
                    .leading(IconName::Search)
                    .trailing(Kbd::shortcut("secondary-k")),
            )
            .child(InputGroup::new(self.website.clone()).leading("https://"))
            .child(
                InputGroup::new(self.price.clone())
                    .leading("$")
                    .trailing("USD"),
            )
    }
}
