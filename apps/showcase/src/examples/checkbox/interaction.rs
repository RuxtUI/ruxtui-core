use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::Checkbox;

const TOPICS: [&str; 3] = ["Releases", "Security alerts", "Weekly summary"];

#[derive(Default)]
pub struct Example {
    topics: [bool; TOPICS.len()],
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(TOPICS.into_iter().enumerate().map(|(index, topic)| {
                Checkbox::new(topic, topic)
                    .checked(self.topics[index])
                    .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                        this.topics[index] = *checked;
                        cx.notify();
                    }))
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn toggles_a_topic(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 2);
        let topics = example.read_with(cx, |example, _| example.topics);
        assert_eq!(topics, [false, true, false]);
    }
}
