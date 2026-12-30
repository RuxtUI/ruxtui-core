use gpui::{Context, IntoElement, Render, Window};
use ruxtui::{IconName, Toggle};

#[derive(Default)]
pub struct Example {
    pinned: bool,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Toggle::new("pin", "Pin to sidebar")
            .icon(IconName::Pin)
            .pressed(self.pinned)
            .on_change(cx.listener(|this, pressed: &bool, _, cx| {
                this.pinned = *pressed;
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
    fn stays_pressed(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        assert!(example.read_with(cx, |example, _| example.pinned));
    }
}
