use gpui::{Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, Badge, BadgeVariant, IconName, ListBox, ListBoxItem};

pub struct Example {
    folder: SharedString,
    opened: Option<SharedString>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            folder: "inbox".into(),
            opened: None,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (border, radius) = (theme.colors.border, theme.radius);
        let status = match &self.opened {
            Some(folder) => format!("Opened {folder}"),
            None => "Press Enter or double click to open".into(),
        };
        div()
            .w(px(280.))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                ListBox::new("folders", "Mail folders")
                    .group("Mail")
                    .item(
                        ListBoxItem::new("inbox", "Inbox")
                            .icon(IconName::Inbox)
                            .trailing(Badge::new("12").variant(BadgeVariant::Secondary)),
                    )
                    .item(ListBoxItem::new("sent", "Sent").icon(IconName::Send))
                    .item(ListBoxItem::new("drafts", "Drafts").icon(IconName::FileText))
                    .group("More")
                    .item(ListBoxItem::new("archive", "Archive").icon(IconName::Archive))
                    .item(
                        ListBoxItem::new("spam", "Spam")
                            .icon(IconName::Trash)
                            .disabled(true),
                    )
                    .selected(Some(self.folder.clone()))
                    .on_change(cx.listener(|this, folder: &SharedString, _, cx| {
                        this.folder = folder.clone();
                        cx.notify();
                    }))
                    .on_activate(cx.listener(|this, folder: &SharedString, _, cx| {
                        this.opened = Some(folder.clone());
                        cx.notify();
                    }))
                    .h(px(240.))
                    .border_1()
                    .border_color(border)
                    .rounded(radius),
            )
            .child(status)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_keyboard_selects_and_opens(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab end enter");
        assert_eq!(
            example.read_with(cx, |example, _| example.opened.clone()),
            Some("archive".into())
        );
    }
}
