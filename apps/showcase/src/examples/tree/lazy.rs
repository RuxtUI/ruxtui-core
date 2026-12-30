use std::time::Duration;

use gpui::{Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use ruxtui::{IconName, Tree, TreeNode, TreeToggle};

#[derive(Default)]
pub struct Example {
    open: bool,
    selected: Option<SharedString>,
    packages: Vec<SharedString>,
}

impl Example {
    fn toggle(&mut self, toggle: &TreeToggle, cx: &mut Context<Self>) {
        self.open = toggle.open;
        cx.notify();
        if !self.open || !self.packages.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            // Stands for a request to a server.
            cx.background_executor().timer(Duration::from_secs(1)).await;
            // Only fails if the view is gone.
            let _ = this.update(cx, |this, cx| {
                this.packages = vec!["gpui".into(), "ruxtui".into()];
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let packages = self.packages.iter().map(|name| {
            TreeNode::new(format!("dependencies/{name}"), name.clone()).icon(IconName::Package)
        });
        div().w(px(280.)).h(px(100.)).child(
            Tree::new("packages", "Packages")
                .nodes([TreeNode::new("dependencies", "Dependencies")
                    .has_children(true)
                    .children(packages)])
                .open(self.open.then_some("dependencies"))
                .selected(self.selected.clone())
                .on_toggle(cx.listener(|this, toggle, _, cx| this.toggle(toggle, cx)))
                .on_change(cx.listener(|this, id: &SharedString, _, cx| {
                    this.selected = Some(id.clone());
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
    fn loads_the_packages_when_opened(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab down right");
        assert!(example.read_with(cx, |example, _| example.packages.is_empty()));
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        cx.simulate_keystrokes("right");
        assert_eq!(
            example.read_with(cx, |example, _| example.selected.clone()),
            Some("dependencies/gpui".into())
        );
    }
}
