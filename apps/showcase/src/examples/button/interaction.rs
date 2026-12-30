use gpui::{Context, IntoElement, Render, Window};
use ruxtui::Button;

#[derive(Default)]
pub struct Example {
    clicks: usize,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("count", format!("Clicked {} times", self.clicks)).on_click(cx.listener(
            |this, _, _, cx| {
                this.clicks += 1;
                cx.notify();
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn counts_clicks(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        activate(cx, 0);
        assert_eq!(example.read_with(cx, |example, _| example.clicks), 2);
    }
}
