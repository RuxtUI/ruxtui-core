use gpui::{Context, IntoElement, Render, Window};
use ruxtui::RadioGroup;

#[derive(Default)]
pub struct Example {
    visibility: usize,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        RadioGroup::new("visibility", "Visibility")
            .options(["Only me", "My team", "Everyone"])
            .selected(Some(self.visibility))
            .on_change(cx.listener(|this, index: &usize, _, cx| {
                this.visibility = *index;
                cx.notify();
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_arrows_select(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab down");
        assert_eq!(example.read_with(cx, |example, _| example.visibility), 1);
    }
}
