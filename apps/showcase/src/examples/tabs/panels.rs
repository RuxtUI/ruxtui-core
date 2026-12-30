use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Card, CardContent, CardDescription, CardHeader, CardTitle, Tabs};

const PANELS: [(&str, &str); 3] = [
    ("Account", "Change your name and your picture."),
    ("Password", "You will have to sign in again."),
    ("Team", "Invite people and choose what they can do."),
];

#[derive(Default)]
pub struct Example {
    selected: usize,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, description) = PANELS[self.selected];
        div().w_full().max_w(px(400.)).child(
            Tabs::new("settings", "Settings")
                .tabs(PANELS.map(|(title, _)| title))
                .selected(self.selected)
                .on_change(cx.listener(|this, index: &usize, _, cx| {
                    this.selected = *index;
                    cx.notify();
                }))
                .child(
                    Card::new()
                        .child(
                            CardHeader::new()
                                .child(CardTitle::new(title))
                                .child(CardDescription::new(description)),
                        )
                        .child(CardContent::new().child("The panel goes here.")),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_arrows_open_a_panel(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab right");
        assert_eq!(example.read_with(cx, |example, _| example.selected), 1);
    }
}
