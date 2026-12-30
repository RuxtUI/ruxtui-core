use gpui::{Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use ruxtui::{Field, ShortcutInput};

pub struct Example {
    search: Option<SharedString>,
    new_file: Option<SharedString>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            search: Some("ctrl-k".into()),
            new_file: None,
        }
    }
}

impl Example {
    fn taken(&self) -> bool {
        self.new_file.is_some() && self.new_file == self.search
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let taken = self.taken();
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .max_w(px(320.))
            .child(
                Field::new("search", "Open search").child(
                    ShortcutInput::new("search", "Open search")
                        .shortcut(self.search.clone())
                        .on_change(cx.listener(|this, shortcut: &Option<SharedString>, _, cx| {
                            this.search = shortcut.clone();
                            cx.notify();
                        })),
                ),
            )
            .child(
                Field::new("new-file", "New file")
                    .description("Press Enter, then the keys.")
                    .error(taken.then_some("Open search already uses it."))
                    .child(
                        ShortcutInput::new("new-file", "New file")
                            .shortcut(self.new_file.clone())
                            .invalid(taken)
                            .on_change(cx.listener(
                                |this, shortcut: &Option<SharedString>, _, cx| {
                                    this.new_file = shortcut.clone();
                                    cx.notify();
                                },
                            )),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{KeyUpEvent, Keystroke, TestAppContext};

    use super::*;
    use crate::testing::open;

    fn record(cx: &mut gpui::VisualTestContext, keys: &str) {
        // The first field has its clear button between the two.
        cx.simulate_keystrokes("tab tab tab enter");
        cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse("enter").unwrap(),
        });
        cx.simulate_keystrokes(keys);
    }

    #[gpui::test]
    fn records_the_keys(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        record(cx, "ctrl-n");
        example.read_with(cx, |example, _| {
            assert_eq!(example.new_file, Some("ctrl-n".into()));
            assert!(!example.taken());
        });
    }

    #[gpui::test]
    fn tells_when_the_shortcut_is_taken(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        record(cx, "ctrl-k");
        assert!(example.read_with(cx, |example, _| example.taken()));
    }
}
