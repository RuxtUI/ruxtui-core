use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    ActiveTheme, Avatar, Badge, BadgeVariant, IconName, Sidebar, SidebarGroup, SidebarItem,
    SidebarTrigger, tokens::space,
};

pub struct Example {
    page: &'static str,
    collapsed: bool,
    settings_open: bool,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            page: "Inbox",
            collapsed: false,
            settings_open: true,
        }
    }
}

impl Example {
    fn item(&self, name: &'static str, cx: &mut Context<Self>) -> SidebarItem {
        SidebarItem::new(name, name)
            .active(self.page == name)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.page = name;
                cx.notify();
            }))
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let unread = Badge::new("12").variant(BadgeVariant::Outline);
        let settings = SidebarItem::new("settings", "Settings")
            .icon(IconName::Settings)
            .items(["General", "Members", "Billing"].map(|name| self.item(name, cx)))
            .open(self.settings_open)
            .on_change(cx.listener(|this, open: &bool, _, cx| {
                this.settings_open = *open;
                cx.notify();
            }));
        let sidebar = Sidebar::new("navigation", "Main")
            .collapsed(self.collapsed)
            .header(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .child(Avatar::new("workspace", "Acme"))
                    .when(!self.collapsed, |this| this.child("Acme")),
            )
            .groups([
                SidebarGroup::new("Workspace").items([
                    self.item("Inbox", cx).icon(IconName::Inbox).badge(unread),
                    self.item("Projects", cx).icon(IconName::Folder),
                ]),
                SidebarGroup::new("Company").items([settings]),
            ]);
        let trigger = SidebarTrigger::new("toggle", "Toggle sidebar")
            .collapsed(self.collapsed)
            .on_change(cx.listener(|this, collapsed: &bool, _, cx| {
                this.collapsed = *collapsed;
                cx.notify();
            }));

        div()
            .flex()
            .w_full()
            .max_w(px(560.))
            .h(px(400.))
            .border_1()
            .border_color(cx.theme().colors.border)
            .child(sidebar)
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(space::SM)
                    .p(space::MD)
                    .child(trigger)
                    .child(div().py(space::XS).child(self.page)),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn the_keyboard_opens_pages_and_collapses_it(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 2);
        example.read_with(cx, |example, _| assert_eq!(example.page, "Projects"));
        activate(cx, 1);
        example.read_with(cx, |example, _| assert!(!example.settings_open));
        activate(cx, 1);
        example.read_with(cx, |example, _| assert!(example.collapsed));
    }
}
