use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, Sheet, Side};

const SIDES: [(&str, Side); 4] = [
    ("Left", Side::Left),
    ("Right", Side::Right),
    ("Top", Side::Top),
    ("Bottom", Side::Bottom),
];

#[derive(Default)]
pub struct Example {
    open: bool,
    side: Side,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = cx.weak_entity();
        let releases = (1..=30).rev();

        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(SIDES.map(|(name, side)| {
                Button::new(name, name)
                    .variant(ButtonVariant::Outline)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open = true;
                        this.side = side;
                        cx.notify();
                    }))
            }))
            .child(
                Sheet::new("releases", "Releases")
                    .description("Every version of the project.")
                    .side(self.side)
                    .open(self.open)
                    .on_close(move |_, cx| {
                        close
                            .update(cx, |this, cx| {
                                this.open = false;
                                cx.notify();
                            })
                            .ok();
                    })
                    .children(releases.map(|minor| format!("Version 1.{minor}"))),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opens_on_each_side(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        for (_, side) in SIDES {
            activate(cx, 1);
            let state = example.read_with(cx, |example, _| (example.open, example.side));
            assert_eq!(state, (true, side));
            cx.simulate_keystrokes("escape");
            assert!(!example.read_with(cx, |example, _| example.open));
        }
    }
}
