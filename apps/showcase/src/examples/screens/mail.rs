use gpui::{
    App, ClickEvent, Context, Div, Entity, Focusable, FontWeight, IntoElement, Render, Role,
    Window, div, prelude::*, px, transparent_black,
};
use ruxtui::{
    ActiveTheme, Attachment, Avatar, Badge, BadgeVariant, Button, ButtonVariant, EmptyState,
    IconName, Input, InputChange, InputGroup, ScrollArea, Sidebar, SidebarGroup, SidebarItem,
    Textarea, Toast, ToastVariant, Toolbar, ToolbarItem, tokens::space,
};

struct Email {
    folder: &'static str,
    starred: bool,
    from: &'static str,
    address: &'static str,
    subject: &'static str,
    time: &'static str,
    tag: Option<(&'static str, BadgeVariant)>,
    unread: bool,
    paragraphs: &'static [&'static str],
    files: &'static [(&'static str, &'static str)],
}

const EMAILS: [Email; 7] = [
    Email {
        folder: "Inbox",
        starred: false,
        from: "Marina Costa",
        address: "marina@studio.dev",
        subject: "New screens for the store",
        time: "09:24",
        tag: Some(("Design", BadgeVariant::Info)),
        unread: true,
        paragraphs: &[
            "Hi Ana,",
            "The screens of the new store are ready. I changed the product page the most: the price \
             and the button to buy now stay in sight while you read the description.",
            "I also made the cart shorter. People can use a coupon without leaving the page, which \
             was the first request of the interviews.",
            "Could you look at them before Thursday? If you agree, Leo can start with the cart.",
            "Thank you,\nMarina",
        ],
        files: &[("store-screens.pdf", "4.2 MB"), ("interviews.md", "18 KB")],
    },
    Email {
        folder: "Inbox",
        starred: false,
        from: "Leo Martins",
        address: "leo@northwind.dev",
        subject: "Release 1.5 is out",
        time: "08:51",
        tag: Some(("Release", BadgeVariant::Success)),
        unread: true,
        paragraphs: &[
            "Good morning!",
            "Version 1.5 went to everyone at 8 a.m. There were no errors in the first hour.",
            "Leo",
        ],
        files: &[],
    },
    Email {
        folder: "Inbox",
        starred: false,
        from: "Bruno Lima",
        address: "bruno@northwind.dev",
        subject: "Slow images in Frankfurt",
        time: "Yesterday",
        tag: Some(("Urgent", BadgeVariant::Warning)),
        unread: false,
        paragraphs: &[
            "Ana,",
            "The service that resizes images uses 91% of its processor in Frankfurt. I added one \
             more server and will look at the cause today.",
            "Bruno",
        ],
        files: &[("processor.csv", "96 KB")],
    },
    Email {
        folder: "Inbox",
        starred: false,
        from: "Julia Alves",
        address: "julia@partners.com",
        subject: "Dates for the workshop",
        time: "Yesterday",
        tag: None,
        unread: false,
        paragraphs: &[
            "Hello Ana,",
            "January 14 and 21 work for us. Which one do you prefer?",
            "Julia",
        ],
        files: &[],
    },
    Email {
        folder: "Inbox",
        starred: true,
        from: "Rust in São Paulo",
        address: "hello@rust-sp.org",
        subject: "Your talk was accepted",
        time: "Monday",
        tag: Some(("Event", BadgeVariant::Outline)),
        unread: false,
        paragraphs: &[
            "Congratulations!",
            "Your talk about native interfaces is on the program. Send us the slides until \
             February 2.",
        ],
        files: &[],
    },
    Email {
        folder: "Inbox",
        starred: false,
        from: "Pedro Rocha",
        address: "pedro@northwind.dev",
        subject: "Lunch on Friday?",
        time: "Monday",
        tag: None,
        unread: false,
        paragraphs: &[
            "There is a new place next to the office. Shall we go?",
            "Pedro",
        ],
        files: &[],
    },
    Email {
        folder: "Drafts",
        starred: false,
        from: "Ana Souza",
        address: "ana@northwind.dev",
        subject: "Slides of the talk",
        time: "Sunday",
        tag: Some(("Event", BadgeVariant::Outline)),
        unread: false,
        paragraphs: &[
            "Hello,",
            "Here are the slides of the talk. They still need a cover.",
        ],
        files: &[],
    },
];

/// Folders, a list to search and the open email with a field to reply.
pub struct Mail {
    folder: &'static str,
    /// Where each email is now.
    folders: [&'static str; EMAILS.len()],
    unread: [bool; EMAILS.len()],
    open: Option<usize>,
    search: Entity<Input>,
    query: String,
    reply: Entity<Textarea>,
}

impl Mail {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| Input::new("Search email", cx).placeholder("Search"));
        cx.subscribe(&search, |this, _, event, cx| {
            if let InputChange::Change(value) = event {
                this.query = value.to_lowercase();
                cx.notify();
            }
        })
        .detach();
        let reply = cx.new(|cx| {
            Textarea::new("Reply", cx)
                .placeholder("Reply to this email")
                .min_rows(2)
                .max_rows(6)
        });
        cx.observe(&reply, |_, _, cx| cx.notify()).detach();
        Self {
            folder: "Inbox",
            folders: EMAILS.map(|email| email.folder),
            unread: EMAILS.map(|email| email.unread),
            open: Some(0),
            search,
            query: String::new(),
            reply,
        }
    }

    /// The emails of the open folder or label that match the search.
    fn found(&self) -> Vec<usize> {
        let here = |index: usize| {
            let email = &EMAILS[index];
            let folder = self.folders[index];
            folder == self.folder
                || folder != "Trash"
                    && (email.starred && self.folder == "Starred"
                        || email.tag.is_some_and(|(tag, _)| tag == self.folder))
        };
        (0..EMAILS.len())
            .filter(|index| here(*index))
            .filter(|index| {
                format!("{} {}", EMAILS[*index].from, EMAILS[*index].subject)
                    .to_lowercase()
                    .contains(&self.query)
            })
            .collect()
    }

    fn show_folder(&mut self, folder: &'static str, cx: &mut Context<Self>) {
        self.folder = folder;
        self.open = self.found().first().copied();
        cx.notify();
    }

    fn show(&mut self, index: usize, cx: &mut Context<Self>) {
        self.open = Some(index);
        self.unread[index] = false;
        cx.notify();
    }

    /// Moves the open email and opens the one that takes its place.
    fn move_to(&mut self, folder: &'static str, cx: &mut Context<Self>) {
        let Some(index) = self.open else { return };
        let place = self.found().iter().position(|found| *found == index);
        self.folders[index] = folder;
        self.unread[index] = false;
        let left = self.found();
        let next = place.unwrap_or(0).min(left.len().saturating_sub(1));
        self.open = left.get(next).copied();
        cx.notify();
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reply.update(cx, |reply, cx| reply.set_value("", cx));
        Toast::new("Reply sent")
            .variant(ToastVariant::Success)
            .show(window, cx);
        cx.notify();
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Sidebar {
        let item = |name: &'static str, icon| {
            SidebarItem::new(name, name)
                .icon(icon)
                .active(self.folder == name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.show_folder(name, cx);
                }))
        };
        let count = |folder: &str, variant| {
            let emails = (0..EMAILS.len()).filter(|index| self.folders[*index] == folder);
            let count = emails
                .filter(|index| self.unread[*index] || folder == "Drafts")
                .count();
            (count > 0).then(|| Badge::new(count.to_string()).variant(variant))
        };
        let inbox = item("Inbox", IconName::Inbox);
        let drafts = item("Drafts", IconName::FileText);
        let groups = [
            SidebarGroup::new("Folders").items([
                match count("Inbox", BadgeVariant::default()) {
                    Some(badge) => inbox.badge(badge),
                    None => inbox,
                },
                item("Starred", IconName::Star),
                item("Sent", IconName::Send),
                match count("Drafts", BadgeVariant::Outline) {
                    Some(badge) => drafts.badge(badge),
                    None => drafts,
                },
                item("Archive", IconName::Archive),
                item("Trash", IconName::Trash),
            ]),
            SidebarGroup::new("Labels").items([
                item("Design", IconName::Tag),
                item("Release", IconName::Tag),
                item("Travel", IconName::Tag),
            ]),
        ];
        Sidebar::new("folders", "Mail")
            .header(
                Button::new("write", "New email")
                    .icon(IconName::SquarePen)
                    .w_full()
                    .on_click(only_replies),
            )
            .groups(groups)
    }

    fn row(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let email = &EMAILS[index];
        let theme = cx.theme();
        let colors = &theme.colors;
        let unread = self.unread[index];
        let weight = if unread {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        };
        let open = self.open == Some(index);
        div()
            .id(("email", index))
            .role(Role::Button)
            .aria_label(format!("{}, {}", email.from, email.subject))
            .tab_index(0)
            .flex()
            .gap(space::MD)
            .p(space::MD)
            .rounded(theme.radius)
            .border_1()
            .border_color(if open {
                colors.border
            } else {
                transparent_black()
            })
            .when(open, |this| this.bg(colors.muted))
            .hover(|this| this.bg(colors.muted))
            .focus_visible(|this| this.border_color(colors.ring))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.show(index, cx);
            }))
            .child(Avatar::new(("sender", index), email.from))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .line_height(px(20.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::SM)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(weight)
                                    .child(email.from),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child(email.time),
                            )
                            .when(unread, |this| {
                                this.child(div().size(px(8.)).rounded_full().bg(colors.info))
                            }),
                    )
                    .child(div().truncate().child(email.subject))
                    .child(
                        div()
                            .truncate()
                            .text_color(colors.muted_foreground)
                            .child(email.paragraphs[1]),
                    )
                    .children(email.tag.map(|(name, variant)| {
                        div()
                            .flex()
                            .pt(space::SM)
                            .child(Badge::new(name).variant(variant))
                    })),
            )
    }

    fn reader(&self, email: &'static Email, cx: &mut Context<Self>) -> Div {
        let ready = !self.reply.read(cx).value().trim().is_empty();
        let colors = &cx.theme().colors;
        let files = email.files.iter().map(|(name, size)| {
            Attachment::new(*name, *name)
                .icon(IconName::FileText)
                .description(*size)
        });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .p(space::SM)
                    .border_b_1()
                    .border_color(colors.border)
                    .child(
                        Toolbar::new("email", "Email")
                            .item(
                                ToolbarItem::new("archive", "Archive")
                                    .icon(IconName::Archive)
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.move_to("Archive", cx)),
                                    ),
                            )
                            .item(
                                ToolbarItem::new("delete", "Delete")
                                    .icon(IconName::Trash)
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.move_to("Trash", cx)),
                                    ),
                            )
                            .item(
                                ToolbarItem::new("later", "Remind me later")
                                    .icon(IconName::Clock)
                                    .on_click(only_replies),
                            )
                            .separator()
                            .item(
                                ToolbarItem::new("label", "Add a label")
                                    .icon(IconName::Tag)
                                    .on_click(only_replies),
                            )
                            .end()
                            .item(
                                ToolbarItem::new("reply", "Reply")
                                    .icon(IconName::Reply)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        window.focus(&this.reply.focus_handle(cx), cx)
                                    })),
                            )
                            .item(
                                ToolbarItem::new("forward", "Forward")
                                    .icon(IconName::Forward)
                                    .on_click(only_replies),
                            ),
                    ),
            )
            .child(
                ScrollArea::new("body", "Email").flex_1().min_h_0().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::LG)
                        .p(space::XL)
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(email.subject),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(space::MD)
                                .child(Avatar::new("author", email.from))
                                .child(
                                    div()
                                        .flex_1()
                                        .line_height(px(19.))
                                        .child(
                                            div().font_weight(FontWeight::MEDIUM).child(email.from),
                                        )
                                        .child(
                                            div()
                                                .text_color(colors.muted_foreground)
                                                .child(email.address),
                                        ),
                                )
                                .child(div().text_color(colors.muted_foreground).child(email.time)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(space::MD)
                                .max_w(px(620.))
                                .line_height(px(23.))
                                .children(email.paragraphs.iter().copied()),
                        )
                        .child(div().flex().flex_wrap().gap(space::SM).children(files)),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::SM)
                    .p(space::LG)
                    .border_t_1()
                    .border_color(colors.border)
                    .child(self.reply.clone())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space::SM)
                            .child(
                                Button::icon_only("attach", "Add a file", IconName::Paperclip)
                                    .variant(ButtonVariant::Ghost)
                                    .on_click(only_replies),
                            )
                            .child(div().flex_1())
                            .child(
                                Button::new("send", "Send")
                                    .icon(IconName::Send)
                                    .disabled(!ready)
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.send(window, cx)),
                                    ),
                            ),
                    ),
            )
    }
}

fn only_replies(_: &ClickEvent, window: &mut Window, cx: &mut App) {
    Toast::new("This example only replies, archives and deletes").show(window, cx);
}

impl Render for Mail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = self
            .found()
            .into_iter()
            .map(|index| self.row(index, cx).into_any_element())
            .collect();
        let list = if rows.is_empty() {
            let (title, icon) = if self.query.is_empty() {
                ("Nothing here", IconName::Inbox)
            } else {
                ("Nothing found", IconName::Search)
            };
            EmptyState::new(title).icon(icon).into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(space::XS)
                .children(rows)
                .into_any_element()
        };
        let reader = match self.open {
            Some(index) => self.reader(&EMAILS[index], cx).into_any_element(),
            None => EmptyState::new("No email open")
                .icon(IconName::Mail)
                .into_any_element(),
        };
        let border = cx.theme().colors.border;

        div()
            .flex()
            .size_full()
            .child(self.sidebar(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(340.))
                    .border_r_1()
                    .border_color(border)
                    .child(
                        div()
                            .p(space::MD)
                            .child(InputGroup::new(self.search.clone()).leading(IconName::Search)),
                    )
                    .child(
                        ScrollArea::new("list", self.folder)
                            .flex_1()
                            .min_h_0()
                            .child(div().px(space::SM).pb(space::SM).child(list)),
                    ),
            )
            .child(reader)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn an_archived_email_leaves_the_inbox(cx: &mut TestAppContext) {
        let (mail, cx) = open(cx, Mail::new);
        mail.update(cx, |mail, cx| {
            assert_eq!(mail.found(), [0, 1, 2, 3, 4, 5]);
            mail.move_to("Archive", cx);
            assert_eq!((mail.open, mail.found().len()), (Some(1), 5));
            mail.show(5, cx);
            mail.move_to("Trash", cx);
            assert_eq!(mail.open, Some(4), "after the last, the one before");
            mail.show_folder("Archive", cx);
            assert_eq!(mail.found(), [0]);
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn folders_and_labels_narrow_the_list(cx: &mut TestAppContext) {
        let (mail, cx) = open(cx, Mail::new);
        for (folder, found) in [
            ("Starred", vec![4]),
            ("Drafts", vec![6]),
            ("Release", vec![1]),
            ("Travel", vec![]),
        ] {
            mail.update(cx, |mail, cx| {
                mail.show_folder(folder, cx);
                assert_eq!(mail.found(), found, "{folder}");
            });
            cx.run_until_parked();
        }
        mail.update(cx, |mail, cx| {
            mail.show_folder("Inbox", cx);
            mail.query = "frankfurt".into();
            assert_eq!(mail.found(), [2]);
        });
    }

    #[gpui::test]
    fn sending_empties_the_reply(cx: &mut TestAppContext) {
        let (mail, cx) = open(cx, Mail::new);
        let reply = mail.read_with(cx, |mail, _| mail.reply.clone());
        reply.update(cx, |reply, cx| reply.set_value("Yes", cx));
        cx.update(|window, cx| mail.update(cx, |mail, cx| mail.send(window, cx)));
        cx.run_until_parked();
        assert!(reply.read_with(cx, |reply, _| reply.value().is_empty()));
    }
}
