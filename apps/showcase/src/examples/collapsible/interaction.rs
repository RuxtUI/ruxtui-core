use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::Collapsible;

#[derive(Default)]
pub struct Example {
    open: bool,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(360.)).child(
            Collapsible::new("details", "What is included")
                .open(self.open)
                .on_change(cx.listener(|this, open: &bool, _, cx| {
                    this.open = *open;
                    cx.notify();
                }))
                .child("Unlimited projects, 10 people and support by email."),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opens(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        assert!(example.read_with(cx, |example, _| example.open));
    }
}
