use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Label, Slider};

pub struct Example {
    volume: f32,
}

impl Default for Example {
    fn default() -> Self {
        Self { volume: 40. }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .max_w(px(320.))
            .child(Label::new(format!("Volume: {}", self.volume)))
            .child(
                Slider::new("volume", "Volume")
                    .value(self.volume)
                    .on_change(cx.listener(|this, value: &f32, _, cx| {
                        this.volume = *value;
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
    fn the_arrows_change_the_volume(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab right right");
        assert_eq!(example.read_with(cx, |example, _| example.volume), 42.);
    }
}
