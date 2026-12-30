use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, IconName, Progress, StatusBar, StatusBarItem};

pub struct Example {
    spaces: usize,
}

impl Default for Example {
    fn default() -> Self {
        Self { spaces: 4 }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let indentation = StatusBarItem::new("indentation", format!("Spaces: {}", self.spaces))
            .tooltip("Change indentation")
            .on_click(cx.listener(|this, _, _, cx| {
                this.spaces = if this.spaces == 4 { 2 } else { 4 };
                cx.notify();
            }));
        div()
            .w_full()
            .max_w(px(560.))
            .border_1()
            .border_color(cx.theme().colors.border)
            .child(div().h(px(96.)))
            .child(
                StatusBar::new("editor-status", "Editor status")
                    .item(StatusBarItem::new("branch", "main").icon(IconName::GitBranch))
                    .item(StatusBarItem::new("errors", "0 errors").icon(IconName::CircleX))
                    .end()
                    .content(Progress::new("indexing", "Indexing").value(60.).w(px(48.)))
                    .item(StatusBarItem::new("position", "Ln 12, Col 4"))
                    .item(indentation)
                    .item(StatusBarItem::new("encoding", "UTF-8")),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn changes_the_indentation(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        assert_eq!(example.read_with(cx, |example, _| example.spaces), 2);
        activate(cx, 0);
        assert_eq!(example.read_with(cx, |example, _| example.spaces), 4);
    }
}
