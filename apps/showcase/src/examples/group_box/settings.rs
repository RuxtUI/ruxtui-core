use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{GroupBox, Switch};

#[derive(Default)]
pub struct Example {
    history: bool,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(360.)).child(
            GroupBox::new("privacy", "Privacy")
                .child(
                    Switch::new("history", "Keep history")
                        .checked(self.history)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.history = *checked;
                            cx.notify();
                        })),
                )
                .child(Switch::new("reports", "Send error reports").disabled(true)),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn changes_a_setting(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        assert!(example.read_with(cx, |example, _| example.history));
    }
}
