use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Label, Rating};

#[derive(Default)]
pub struct Example {
    score: f32,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(Label::new(match self.score {
                0. => "Your score".into(),
                score => format!("Your score: {score} of 5"),
            }))
            .child(
                Rating::new("score", "Your score")
                    .value(self.score)
                    .on_change(cx.listener(|this, score: &f32, _, cx| {
                        this.score = *score;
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
    fn the_arrows_change_the_score(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab right right");
        assert_eq!(example.read_with(cx, |example, _| example.score), 3.);
    }
}
