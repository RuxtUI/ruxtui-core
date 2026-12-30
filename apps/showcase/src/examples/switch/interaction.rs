use gpui::{Context, IntoElement, Render, Window};
use ruxtui::Switch;

#[derive(Default)]
pub struct Example {
    airplane_mode: bool,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Switch::new("airplane-mode", "Airplane mode")
            .checked(self.airplane_mode)
            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                this.airplane_mode = *checked;
                cx.notify();
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn flips(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        assert!(example.read_with(cx, |example, _| example.airplane_mode));
    }
}
