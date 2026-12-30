use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Button, ButtonVariant, Step, Stepper, tokens::space};

const STEPS: [(&str, &str); 3] = [
    ("Address", "Where to send it"),
    ("Payment", "Card or transfer"),
    ("Review", "Check the order"),
];

#[derive(Default)]
pub struct Example {
    current: usize,
}

impl Example {
    fn go_to(&mut self, step: usize, cx: &mut Context<Self>) {
        self.current = step;
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.current;
        let steps = STEPS.into_iter().enumerate();
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(space::XL)
            .w_full()
            .max_w(px(480.))
            .child(
                Stepper::new("checkout", "Checkout")
                    .steps(steps.map(|(index, (title, description))| {
                        Step::new(title)
                            .description(description)
                            .disabled(index > current)
                    }))
                    .current(current)
                    .on_change(cx.listener(|this, step: &usize, _, cx| this.go_to(*step, cx))),
            )
            .child(if current < STEPS.len() {
                Button::new("continue", "Continue")
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to(current + 1, cx)))
            } else {
                Button::new("restart", "Start again")
                    .variant(ButtonVariant::Outline)
                    .on_click(cx.listener(|this, _, _, cx| this.go_to(0, cx)))
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn goes_forward_with_the_button_and_back_with_a_step(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        let current =
            |cx: &mut gpui::VisualTestContext| example.read_with(cx, |example, _| example.current);
        activate(cx, 2);
        assert_eq!(current(cx), 1);
        // From the button, Tab wraps around to the first step.
        activate(cx, 1);
        assert_eq!(current(cx), 0);
        for step in 1..=3 {
            example.update(cx, |example, cx| example.go_to(step, cx));
            cx.run_until_parked();
        }
        cx.update(|window, cx| window.blur(cx));
        activate(cx, 4);
        assert_eq!(current(cx), 0);
    }
}
