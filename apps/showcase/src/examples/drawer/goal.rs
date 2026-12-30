use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, Drawer, Slider};

pub struct Example {
    open: bool,
    words: f32,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            open: false,
            words: 500.,
        }
    }
}

impl Example {
    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = cx.weak_entity();
        div()
            .child(
                Button::new("open", "Set a goal")
                    .variant(ButtonVariant::Outline)
                    .on_click(cx.listener(|this, _, _, cx| this.set_open(true, cx))),
            )
            .child(
                Drawer::new("goal", "Daily goal")
                    .description("How much you want to write each day.")
                    .open(self.open)
                    .on_close(move |_, cx| {
                        close.update(cx, |this, cx| this.set_open(false, cx)).ok();
                    })
                    .child(format!("{} words", self.words))
                    .child(
                        Slider::new("words", "Words")
                            .range(100., 2000.)
                            .step(100.)
                            .value(self.words)
                            .on_change(cx.listener(|this, words: &f32, _, cx| {
                                this.words = *words;
                                cx.notify();
                            })),
                    )
                    .action(
                        Button::new("save", "Save")
                            .on_click(cx.listener(|this, _, _, cx| this.set_open(false, cx))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn sets_a_goal(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        assert!(example.read_with(cx, |example, _| example.open));
        cx.simulate_keystrokes("right right");
        assert_eq!(example.read_with(cx, |example, _| example.words), 700.);
        cx.simulate_keystrokes("escape");
        assert!(!example.read_with(cx, |example, _| example.open));
    }
}
