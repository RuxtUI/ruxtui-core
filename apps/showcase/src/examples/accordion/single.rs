use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Accordion, Collapsible};

const QUESTIONS: [(&str, &str); 3] = [
    (
        "Can I change the plan later?",
        "Yes, at any time. The price changes on the next invoice.",
    ),
    (
        "Is there a free trial?",
        "Yes, for 14 days and without a card.",
    ),
    (
        "Can I cancel?",
        "Yes. You keep access until the end of the month.",
    ),
];

pub struct Example {
    open: Option<usize>,
}

impl Default for Example {
    fn default() -> Self {
        Self { open: Some(0) }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(400.)).child(
            Accordion::new("questions", "Questions").items(QUESTIONS.into_iter().enumerate().map(
                |(index, (question, answer))| {
                    Collapsible::new(index, question)
                        .open(self.open == Some(index))
                        .on_change(cx.listener(move |this, open: &bool, _, cx| {
                            this.open = open.then_some(index);
                            cx.notify();
                        }))
                        .child(answer)
                },
            )),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opens_one_at_a_time(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 2);
        assert_eq!(example.read_with(cx, |example, _| example.open), Some(1));
    }
}
