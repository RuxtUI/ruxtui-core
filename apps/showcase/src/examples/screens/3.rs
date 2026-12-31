use gpui::{
    Context, Entity, FontWeight, IntoElement, Render, Window, div, prelude::*, px,
    transparent_black,
};
use ruxtui::{
    ActiveTheme, Attachment, Avatar, Badge, BadgeVariant, Button, ButtonVariant, EmptyState,
    IconName, Input, InputChange, InputGroup, ScrollArea, Sidebar, SidebarGroup, SidebarItem,
    Textarea, Toolbar, ToolbarItem, tokens::space,
};

struct Email {
    from: &'static str,
    address: &'static str,
    subject: &'static str,
    time: &'static str,
    tag: Option<(&'static str, BadgeVariant)>,
    unread: bool,
    paragraphs: &'static [&'static str],
    files: &'static [(&'static str, &'static str)],
}

const EMAILS: [Email; 6] = [
    Email {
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
];

/// Folders, a list to search and the open email with a field to reply.
pub struct Mail {
    folder: &'static str,
    open: usize,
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
        Self {
            folder: "Inbox",
            open: 0,
            search,
            query: String::new(),
            reply: cx.new(|cx| {
                Textarea::new("Reply", cx)
                    .placeholder("Reply to this email")
                    .min_rows(2)
                    .max_rows(6)
            }),
        }
    }

    fn matches(&self, email: &Email) -> bool {
        format!("{} {}", email.from, email.subject)
            .to_lowercase()
            .contains(&self.query)
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Sidebar {
        let item = |name: &'static str, icon| {
            SidebarItem::new(name, name)
                .icon(icon)
                .active(self.folder == name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.folder = name;
                    cx.notify();
                }))
        };
        let groups = [
            SidebarGroup::new("Folders").items([
                item("Inbox", IconName::Inbox).badge(Badge::new("2")),
                item("Starred", IconName::Star),
                item("Sent", IconName::Send),
                item("Drafts", IconName::FileText)
                    .badge(Badge::new("1").variant(BadgeVariant::Outline)),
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
                    .w_full(),
            )
            .groups(groups)
    }

    fn row(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let email = &EMAILS[index];
        let theme = cx.theme();
        let colors = &theme.colors;
        let weight = if email.unread {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        };
        let open = self.open == index;
        div()
            .id(("email", index))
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
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open = index;
                cx.notify();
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
                            .when(email.unread, |this| {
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

    fn reader(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let email = &EMAILS[self.open];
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
                            .item(ToolbarItem::new("archive", "Archive").icon(IconName::Archive))
                            .item(ToolbarItem::new("delete", "Delete").icon(IconName::Trash))
                            .item(
                                ToolbarItem::new("later", "Remind me later").icon(IconName::Clock),
                            )
                            .separator()
                            .item(ToolbarItem::new("label", "Add a label").icon(IconName::Tag))
                            .end()
                            .item(ToolbarItem::new("reply", "Reply").icon(IconName::Reply))
                            .item(ToolbarItem::new("forward", "Forward").icon(IconName::Forward)),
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
                                    .variant(ButtonVariant::Ghost),
                            )
                            .child(div().flex_1())
                            .child(Button::new("send", "Send").icon(IconName::Send)),
                    ),
            )
    }
}

impl Render for Mail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = (0..EMAILS.len())
            .filter(|index| self.matches(&EMAILS[*index]))
            .map(|index| self.row(index, cx).into_any_element())
            .collect();
        let list = if rows.is_empty() {
            EmptyState::new("Nothing found")
                .description("Try another name or subject.")
                .icon(IconName::Search)
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(space::XS)
                .children(rows)
                .into_any_element()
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
            .child(self.reader(cx))
    }
}