use std::collections::HashSet;

use gpui::{Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, IconName, Tree, TreeNode, TreeToggle};

pub struct Example {
    open: HashSet<SharedString>,
    selected: Option<SharedString>,
    opened: Option<SharedString>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            open: HashSet::from(["src".into()]),
            selected: Some("src/main.rs".into()),
            opened: None,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (border, radius) = (theme.colors.border, theme.radius);
        let status = match &self.opened {
            Some(id) => format!("Activated {id}"),
            None => "Press Enter or double click to activate".into(),
        };
        div()
            .w(px(280.))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                Tree::new("files", "Project files")
                    .nodes([
                        folder("src", "src").children([
                            folder("src/components", "components").children([
                                file("src/components/button.rs", "button.rs"),
                                file("src/components/tree.rs", "tree.rs"),
                            ]),
                            file("src/lib.rs", "lib.rs"),
                            file("src/main.rs", "main.rs"),
                        ]),
                        folder("benches", "benches").children([file("benches/draw.rs", "draw.rs")]),
                        file("Cargo.toml", "Cargo.toml"),
                        file("README.md", "README.md"),
                    ])
                    .open(self.open.iter().cloned())
                    .selected(self.selected.clone())
                    .on_toggle(cx.listener(|this, toggle: &TreeToggle, _, cx| {
                        if toggle.open {
                            this.open.insert(toggle.id.clone());
                        } else {
                            this.open.remove(&toggle.id);
                        }
                        cx.notify();
                    }))
                    .on_change(cx.listener(|this, id: &SharedString, _, cx| {
                        this.selected = Some(id.clone());
                        cx.notify();
                    }))
                    .on_activate(cx.listener(|this, id: &SharedString, _, cx| {
                        this.opened = Some(id.clone());
                        cx.notify();
                    }))
                    .h(px(260.))
                    .p_1()
                    .border_1()
                    .border_color(border)
                    .rounded(radius),
            )
            .child(status)
    }
}

fn folder(id: &'static str, name: &'static str) -> TreeNode {
    TreeNode::new(id, name)
        .icon(IconName::Folder)
        .open_icon(IconName::FolderOpen)
}

fn file(id: &'static str, name: &'static str) -> TreeNode {
    TreeNode::new(id, name).icon(IconName::File)
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_keyboard_opens_selects_and_activates(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab home down right right enter");
        example.read_with(cx, |example, _| {
            assert!(example.open.contains("src/components"));
            assert_eq!(example.opened.as_deref(), Some("src/components/button.rs"));
        });
    }
}
