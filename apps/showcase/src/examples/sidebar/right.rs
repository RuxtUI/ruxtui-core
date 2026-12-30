use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    ActiveTheme, IconName, Sidebar, SidebarGroup, SidebarItem, SidebarTrigger, tokens::space,
};

pub struct Example {
    panel: &'static str,
    collapsed: bool,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            panel: "Comments",
            collapsed: true,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = [
            ("Details", IconName::Info),
            ("Comments", IconName::MessageSquare),
            ("History", IconName::Clock),
        ]
        .map(|(name, icon)| {
            SidebarItem::new(name, name)
                .icon(icon)
                .active(self.panel == name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.panel = name;
                    cx.notify();
                }))
        });
        let trigger = SidebarTrigger::new("toggle", "Toggle document sidebar")
            .right_side(true)
            .collapsed(self.collapsed)
            .on_change(cx.listener(|this, collapsed: &bool, _, cx| {
                this.collapsed = *collapsed;
                cx.notify();
            }));

        div()
            .flex()
            .w_full()
            .max_w(px(560.))
            .h(px(240.))
            .border_1()
            .border_color(cx.theme().colors.border)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_start()
                    .justify_between()
                    .p(space::MD)
                    .child(self.panel)
                    .child(trigger),
            )
            .child(
                Sidebar::new("document", "Document")
                    .right_side(true)
                    .collapsed(self.collapsed)
                    .groups([SidebarGroup::new("Document").items(items)]),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn it_works_expanded_and_collapsed(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        example.read_with(cx, |example, _| assert!(!example.collapsed));
        activate(cx, 1);
        example.read_with(cx, |example, _| assert_eq!(example.panel, "Details"));
    }
}
