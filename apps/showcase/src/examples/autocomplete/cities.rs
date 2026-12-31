use gpui::{Context, Entity, Focusable, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Autocomplete, Field, Input};

const CITIES: [&str; 8] = [
    "Berlin",
    "Buenos Aires",
    "Lisbon",
    "London",
    "Montreal",
    "Mumbai",
    "São Paulo",
    "Tokyo",
];

pub struct Example {
    city: Entity<Input>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            city: cx.new(|cx| Input::new("City", cx).placeholder("Type to search")),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(280.)).child(
            Field::new("city", "City")
                .target(self.city.focus_handle(cx))
                .description("Any city works, even one that is not in the list.")
                .child(Autocomplete::new(self.city.clone()).suggestions(CITIES)),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn completes_a_city(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("sao");
        cx.simulate_keystrokes("down enter");
        let city = example.read_with(cx, |example, cx| example.city.read(cx).value().clone());
        assert_eq!(city, "São Paulo");
    }
}
