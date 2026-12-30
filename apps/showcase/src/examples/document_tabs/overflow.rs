use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{DocumentTab, DocumentTabs, IconName};

const PAGES: [&str; 8] = [
    "Release notes",
    "Roadmap for the next version",
    "Meeting of the design team",
    "Budget",
    "Interview questions",
    "Travel",
    "Ideas",
    "Reading list",
];

#[derive(Default)]
pub struct Example {
    active: usize,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().max_w(px(420.)).child(
            DocumentTabs::new("pages", "Open pages")
                .tabs(PAGES.map(|title| DocumentTab::new(title, title).icon(IconName::File)))
                .selected(Some(self.active))
                .on_change(cx.listener(|this, index: &usize, _, cx| {
                    this.active = *index;
                    cx.notify();
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn end_opens_the_last_page(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab end");
        assert_eq!(example.read_with(cx, |example, _| example.active), 7);
    }
}
