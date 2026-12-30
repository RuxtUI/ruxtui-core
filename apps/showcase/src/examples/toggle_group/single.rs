use gpui::{Context, IntoElement, Render, Window};
use ruxtui::{IconName, Toggle, ToggleGroup};

const ALIGNMENTS: [(&str, IconName); 3] = [
    ("Left", IconName::TextAlignStart),
    ("Center", IconName::TextAlignCenter),
    ("Right", IconName::TextAlignEnd),
];

#[derive(Default)]
pub struct Example {
    alignment: usize,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ToggleGroup::new("alignment", "Alignment").items(ALIGNMENTS.into_iter().enumerate().map(
            |(index, (name, icon))| {
                Toggle::new(name, name)
                    .icon(icon)
                    .pressed(self.alignment == index)
                    .on_change(cx.listener(move |this, _, _, cx| {
                        this.alignment = index;
                        cx.notify();
                    }))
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
    fn presses_one(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab right");
        activate(cx, 0);
        assert_eq!(example.read_with(cx, |example, _| example.alignment), 1);
    }
}
