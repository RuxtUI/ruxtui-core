use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Align, Button, ButtonVariant, Popover, Side};

const PLACEMENTS: [(&str, Side, Align); 4] = [
    ("Top", Side::Top, Align::Center),
    ("Right", Side::Right, Align::Start),
    ("Bottom", Side::Bottom, Align::End),
    ("Left", Side::Left, Align::Center),
];

#[derive(Default)]
pub struct Example {
    open: Option<usize>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let popovers = PLACEMENTS.iter().enumerate();
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(popovers.map(|(index, &(label, side, align))| {
                let trigger = Button::new("open", label).variant(ButtonVariant::Outline);
                Popover::new(label, trigger)
                    .side(side)
                    .align(align)
                    .open(self.open == Some(index))
                    .on_open_change(cx.listener(move |this, open: &bool, _, cx| {
                        this.open = open.then_some(index);
                        cx.notify();
                    }))
                    .w(px(180.))
                    .child(format!("{side:?}, {align:?}"))
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opens_one_at_a_time(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 2);
        assert_eq!(example.read_with(cx, |example, _| example.open), Some(1));
        cx.simulate_keystrokes("escape");
        activate(cx, 1);
        assert_eq!(example.read_with(cx, |example, _| example.open), Some(2));
    }
}
