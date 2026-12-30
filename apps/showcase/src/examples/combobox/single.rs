use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::Combobox;

const COUNTRIES: [&str; 12] = [
    "Argentina",
    "Brazil",
    "Canada",
    "France",
    "Germany",
    "India",
    "Japan",
    "Mexico",
    "Portugal",
    "Spain",
    "United Kingdom",
    "United States",
];

#[derive(Default)]
pub struct Example {
    country: Option<usize>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(240.)).child(
            Combobox::new("country", "Country")
                .placeholder("Choose a country")
                .options(COUNTRIES)
                .selected(self.country)
                .clearable(true)
                .on_change(cx.listener(|this, index: &Option<usize>, _, cx| {
                    this.country = *index;
                    cx.notify();
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn finds_a_country_and_clears_it(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab enter");
        cx.simulate_input("united");
        cx.simulate_keystrokes("down enter");
        assert_eq!(
            example.read_with(cx, |example, _| example.country),
            Some(11)
        );
        cx.simulate_keystrokes("backspace");
        assert_eq!(example.read_with(cx, |example, _| example.country), None);
    }
}
