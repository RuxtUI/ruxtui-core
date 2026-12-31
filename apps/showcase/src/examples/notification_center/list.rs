use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, IconName, NotificationCenter, NotificationItem, ToastVariant};

struct Entry {
    title: &'static str,
    description: &'static str,
    time: &'static str,
    variant: ToastVariant,
    icon: Option<IconName>,
    unread: bool,
}

pub struct Example {
    entries: Vec<Entry>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            entries: vec![
                Entry {
                    title: "Deploy failed",
                    description: "The build of the website stopped.",
                    time: "2 min ago",
                    variant: ToastVariant::Destructive,
                    icon: None,
                    unread: true,
                },
                Entry {
                    title: "Ana commented on your file",
                    description: "\"Can we make the title shorter?\"",
                    time: "1 hour ago",
                    variant: ToastVariant::Default,
                    icon: Some(IconName::MessageSquare),
                    unread: true,
                },
                Entry {
                    title: "Backup finished",
                    description: "All 24 files are safe.",
                    time: "Yesterday",
                    variant: ToastVariant::Success,
                    icon: None,
                    unread: false,
                },
            ],
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.entries.iter().map(|entry| {
            let item = NotificationItem::new(entry.title, entry.title, entry.time)
                .description(entry.description)
                .variant(entry.variant)
                .unread(entry.unread);
            match entry.icon {
                Some(icon) => item.icon(icon),
                None => item,
            }
        });
        let center = NotificationCenter::new("notifications", "Notifications")
            .items(items)
            .on_open(cx.listener(|this, index: &usize, _, cx| {
                this.entries[*index].unread = false;
                cx.notify();
            }))
            .on_dismiss(cx.listener(|this, index: &usize, _, cx| {
                this.entries.remove(*index);
                cx.notify();
            }))
            .on_read_all({
                let this = cx.entity();
                move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.entries
                            .iter_mut()
                            .for_each(|entry| entry.unread = false);
                        cx.notify();
                    })
                }
            })
            .on_clear({
                let this = cx.entity();
                move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.entries.clear();
                        cx.notify();
                    })
                }
            });
        div()
            .w_full()
            .max_w(px(400.))
            .h(px(360.))
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().colors.border)
            .child(center)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opening_a_notification_marks_it_as_read(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 3);
        assert!(!example.read_with(cx, |example, _| example.entries[0].unread));
    }
}
