use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Combobox, Field};

const LANGUAGES: [&str; 8] = [
    "C#",
    "Go",
    "Java",
    "Kotlin",
    "Python",
    "Rust",
    "Swift",
    "TypeScript",
];

#[derive(Default)]
pub struct Example {
    languages: Vec<usize>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(280.)).child(
            Field::new("languages-field", "Languages")
                .description("The ones used in the project.")
                .child(
                    Combobox::new("languages", "Languages")
                        .placeholder("Choose languages")
                        .options(LANGUAGES)
                        .selected_many(self.languages.iter().copied())
                        .clearable(true)
                        .on_change_many(cx.listener(|this, indexes: &[usize], _, cx| {
                            this.languages = indexes.to_vec();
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
    fn adds_and_removes_languages(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab enter down enter end enter");
        let languages = example.read_with(cx, |example, _| example.languages.clone());
        assert_eq!(languages, [1, 7]);
        cx.simulate_keystrokes("enter");
        let languages = example.read_with(cx, |example, _| example.languages.clone());
        assert_eq!(languages, [1]);
    }
}
