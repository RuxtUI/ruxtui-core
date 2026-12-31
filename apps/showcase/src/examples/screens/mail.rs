use gpui::{Context, Entity, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use ruxtui::{
    ActiveTheme, Attachment, Avatar, Badge, BadgeVariant, Button, ButtonVariant, EmptyState,
    Heading, HeadingLevel, IconName, Input, InputChange, InputGroup, ListBox, ListBoxItem,
    Paragraph, PromptInput, ScrollArea, Sidebar, SidebarGroup, SidebarItem, SidebarTrigger,
    Textarea, Toast, ToastVariant, Toggle,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// Under this width, the names of the folders leave the screen.
const NARROW: f32 = 1100.;

const FOLDERS: [(&str, IconName); 4] = [
    ("Inbox", IconName::Inbox),
    ("Sent", IconName::Send),
    ("Archive", IconName::Archive),
    ("Trash", IconName::Trash),
];
const INBOX: usize = 0;
const SENT: usize = 1;
const ARCHIVE: usize = 2;
const TRASH: usize = 3;

const LABELS: [(&str, BadgeVariant); 3] = [
    ("Work", BadgeVariant::Info),
    ("Travel", BadgeVariant::Success),
    ("Bills", BadgeVariant::Warning),
];

struct Mail {
    from: &'static str,
    address: &'static str,
    subject: &'static str,
    time: &'static str,
    label: usize,
    body: &'static [&'static str],
    file: Option<(&'static str, &'static str)>,
    replies: Vec<SharedString>,
    folder: usize,
    unread: bool,
    starred: bool,
}

fn mails() -> Vec<Mail> {
    let mail = |from, address, subject, time, label, body| Mail {
        from,
        address,
        subject,
        time,
        label,
        body,
        file: None,
        replies: Vec::new(),
        folder: INBOX,
        unread: false,
        starred: false,
    };
    vec![
        Mail {
            starred: true,
            file: Some(("release-plan.pdf", "PDF, 240 KB")),
            ..mail(
                "Ana Souza",
                "ana@example.com",
                "Plan for the next release",
                "09:42",
                0,
                &[
                    "Hi! I wrote down what we agreed on yesterday. The file has the dates and who takes care of each part.",
                    "The settings screen is the only one without an owner. Could you take it? Two days should be enough, and Leo can review it on Thursday.",
                    "If the dates work for you, I will send the plan to everyone this afternoon.",
                ],
            )
        },
        Mail {
            unread: true,
            ..mail(
                "Leo Martins",
                "leo@example.com",
                "Review of the new sidebar",
                "08:15",
                0,
                &[
                    "I went through the sidebar with the keyboard and with a screen reader. Everything can be reached, and the order makes sense.",
                    "Two small things: the badge is hard to read when the item is selected, and Escape should close the menu of the account.",
                ],
            )
        },
        mail(
            "Blue Train",
            "tickets@example.com",
            "Your trip to Porto",
            "Yesterday",
            1,
            &[
                "Your seats are confirmed. The train leaves on Friday at 07:30 from platform 4.",
                "Coach 6, seats 21 and 22, by the window. You can change the trip for free until the day before.",
            ],
        ),
        Mail {
            unread: true,
            ..mail(
                "Mia Chen",
                "mia@example.com",
                "Photos of the workshop",
                "Yesterday",
                0,
                &[
                    "Thank you for coming! The photos are in the shared folder, by day.",
                    "We are thinking of another one in March, about drawing interfaces. Would you like to open it?",
                ],
            )
        },
        Mail {
            file: Some(("invoice-2041.pdf", "PDF, 86 KB")),
            ..mail(
                "Green Power",
                "bills@example.com",
                "Invoice of December",
                "Mon",
                2,
                &[
                    "Your invoice is ready. The total is $64.20, 8% less than in the month before.",
                    "It will be charged on January 10. There is nothing for you to do.",
                ],
            )
        },
        Mail {
            folder: SENT,
            ..mail(
                "You",
                "you@example.com",
                "Notes of the meeting",
                "Mon",
                0,
                &["The notes are in the usual place. Tell me if something is missing."],
            )
        },
    ]
}

/// A mail application: folders, a list with search and the open message with its answers.
pub struct MailApp {
    mails: Vec<Mail>,
    folder: usize,
    open: Option<usize>,
    search: Entity<Input>,
    query: String,
    answer: Entity<Textarea>,
    /// What the user chose, instead of what the width of the window asks for.
    collapsed: Option<bool>,
}

impl MailApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| Input::new("Search mail", cx).placeholder("Search mail"));
        cx.subscribe(&search, |this, _, event, cx| {
            if let InputChange::Change(value) = event {
                this.query = value.to_lowercase();
                cx.notify();
            }
        })
        .detach();
        let answer = cx.new(|cx| {
            Textarea::new("Answer", cx)
                .placeholder("Write an answer")
                .max_rows(5)
        });
        cx.subscribe(&answer, |this, _, event, cx| {
            if *event == InputChange::Submit {
                this.send(cx);
            }
        })
        .detach();
        Self {
            mails: mails(),
            folder: INBOX,
            open: Some(0),
            search,
            query: String::new(),
            answer,
            collapsed: None,
        }
    }

    fn found(&self) -> Vec<usize> {
        let matches = |mail: &Mail| {
            [mail.from, mail.subject]
                .iter()
                .any(|text| text.to_lowercase().contains(&self.query))
        };
        (0..self.mails.len())
            .filter(|index| self.mails[*index].folder == self.folder)
            .filter(|index| matches(&self.mails[*index]))
            .collect()
    }

    fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        self.open = Some(index);
        self.mails[index].unread = false;
        self.answer
            .update(cx, |answer, cx| answer.set_value("", cx));
        cx.notify();
    }

    fn open_folder(&mut self, folder: usize, cx: &mut Context<Self>) {
        self.folder = folder;
        self.open = None;
        cx.notify();
    }

    /// Takes the open message to another folder and opens the next one.
    fn move_to(&mut self, folder: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.open else { return };
        let before = self.found();
        let from = std::mem::replace(&mut self.mails[index].folder, folder);
        let place = before.iter().position(|mail| *mail == index).unwrap_or(0);
        let left = self.found();
        self.open = left.get(place).or(left.last()).copied();
        let this = cx.weak_entity();
        Toast::new(format!("Moved to {}", FOLDERS[folder].0))
            .description(self.mails[index].subject)
            .action("Undo", move |_, _, cx| {
                this.update(cx, |this, cx| {
                    this.mails[index].folder = from;
                    this.open = Some(index);
                    cx.notify();
                })
                .ok();
            })
            .show(window, cx);
        cx.notify();
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let text = self.answer.read(cx).value().trim().to_owned();
        let Some(index) = self.open.filter(|_| !text.is_empty()) else {
            return;
        };
        self.mails[index].replies.push(text.into());
        self.answer
            .update(cx, |answer, cx| answer.set_value("", cx));
        cx.notify();
    }

    fn folders(&self, collapsed: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let unread = self
            .mails
            .iter()
            .filter(|mail| mail.unread && mail.folder == INBOX)
            .count();
        let items = FOLDERS
            .into_iter()
            .enumerate()
            .map(|(index, (name, icon))| {
                let item = SidebarItem::new(name, name)
                    .icon(icon)
                    .active(self.folder == index)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_folder(index, cx)));
                if index == INBOX && unread > 0 {
                    item.badge(Badge::new(unread.to_string()))
                } else {
                    item
                }
            });
        let compose = if collapsed {
            Button::icon_only("compose", "New message", IconName::PenLine).size(ControlSize::Sm)
        } else {
            Button::new("compose", "New message")
                .icon(IconName::PenLine)
                .w_full()
        };
        let compose = compose.on_click(|_, window, cx| {
            Toast::new("This example only answers messages")
                .variant(ToastVariant::Info)
                .show(window, cx);
        });
        Sidebar::new("folders", "Folders")
            .collapsed(collapsed)
            .header(compose)
            .groups([SidebarGroup::new("Mail").items(items)])
    }

    fn list(&self, collapsed: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let (muted, border, dot) = (colors.muted_foreground, colors.border, colors.info);
        let rows = self.found().into_iter().map(|index| {
            let mail = &self.mails[index];
            let unread = div()
                .size(px(7.))
                .rounded_full()
                .when(mail.unread, |this| this.bg(dot));
            ListBoxItem::new(index.to_string(), mail.from)
                .description(mail.subject)
                .media(Avatar::new(("avatar", index), mail.from))
                .trailing(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(space::SM)
                        .text_token(text::XS)
                        .text_color(muted)
                        .child(mail.time)
                        .child(unread),
                )
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(312.))
            .h_full()
            .border_r_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(space::SM)
                    .p(space::MD)
                    .child(
                        SidebarTrigger::new("toggle", "Folders")
                            .collapsed(collapsed)
                            .on_change(cx.listener(|this, collapsed: &bool, _, cx| {
                                this.collapsed = Some(*collapsed);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(InputGroup::new(self.search.clone()).leading(IconName::Search)),
                    ),
            )
            .child(
                ListBox::new("mails", FOLDERS[self.folder].0)
                    .items(rows)
                    .selected(self.open.map(|index| index.to_string()))
                    .on_change(cx.listener(|this, value: &SharedString, _, cx| {
                        if let Ok(index) = value.parse() {
                            this.open(index, cx);
                        }
                    }))
                    .empty("Nothing here")
                    .flex_1()
                    .min_h_0()
                    .border_0(),
            )
    }

    fn actions(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let move_to = |id: &'static str, label: &'static str, icon, folder| {
            Button::icon_only(id, label, icon)
                .variant(ButtonVariant::Ghost)
                .disabled(self.mails[index].folder == folder)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.move_to(folder, window, cx);
                }))
        };
        let (label, color) = LABELS[self.mails[index].label];
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(space::XS)
            .px(space::LG)
            .py(space::MD)
            .border_b_1()
            .border_color(cx.theme().colors.border)
            .child(move_to("archive", "Archive", IconName::Archive, ARCHIVE))
            .child(move_to("delete", "Delete", IconName::Trash, TRASH))
            .child(
                Toggle::icon_only("star", "Star", IconName::Star)
                    .pressed(self.mails[index].starred)
                    .on_change(cx.listener(move |this, starred: &bool, _, cx| {
                        this.mails[index].starred = *starred;
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(Badge::new(label).variant(color))
    }

    fn message(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let mail = &self.mails[index];
        let muted = cx.theme().colors.muted_foreground;
        let writer = |id: usize, name: &'static str, address: &'static str, time: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(space::MD)
                .child(Avatar::new(("writer", id), name))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(weight::MEDIUM).child(name))
                        .child(div().text_token(text::SM).text_color(muted).child(address)),
                )
                .child(div().text_token(text::SM).text_color(muted).child(time))
        };
        let replies = mail.replies.iter().enumerate().map(|(index, reply)| {
            div()
                .flex()
                .flex_col()
                .gap(space::MD)
                .pt(space::XL)
                .border_t_1()
                .border_color(cx.theme().colors.border)
                .child(writer(index + 1, "You", "you@example.com", "Now"))
                .child(Paragraph::new(reply.clone()))
        });
        let text = div()
            .flex()
            .flex_col()
            .gap(space::XL)
            .p(space::XL)
            .max_w(px(720.))
            .child(Heading::new("subject", mail.subject).level(HeadingLevel::Two))
            .child(writer(0, mail.from, mail.address, mail.time))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::MD)
                    .children(mail.body.iter().map(|text| Paragraph::new(*text))),
            )
            .children(mail.file.map(|(name, size)| {
                div().w(px(260.)).child(
                    Attachment::new("file", name)
                        .description(size)
                        .icon(IconName::FileText),
                )
            }))
            .children(replies);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.actions(index, cx))
            .child(
                ScrollArea::new(("message", index), mail.subject)
                    .flex_1()
                    .min_h_0()
                    .child(text),
            )
            .child(
                div()
                    .flex_none()
                    .px(space::XL)
                    .pb(space::LG)
                    .max_w(px(720.))
                    .child(PromptInput::new(self.answer.clone()).labels("Send the answer", "Stop")),
            )
    }
}

impl Render for MailApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width < px(NARROW);
        let collapsed = self.collapsed.unwrap_or(narrow);
        let message = match self.open {
            Some(index) => self.message(index, cx).into_any_element(),
            None => EmptyState::new("No message open")
                .description("Choose one from the list to read it.")
                .icon(IconName::MailOpen)
                .flex_1()
                .into_any_element(),
        };
        div()
            .flex()
            .size_full()
            .child(self.folders(collapsed, cx))
            .child(self.list(collapsed, cx))
            .child(message)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn search_narrows_the_folder(cx: &mut TestAppContext) {
        let (mail, cx) = open(cx, MailApp::new);
        assert_eq!(mail.read_with(cx, |mail, _| mail.found().len()), 5);
        mail.update(cx, |mail, _| mail.query = "trip".into());
        assert_eq!(mail.read_with(cx, |mail, _| mail.found()), [2]);
        mail.update(cx, |mail, cx| mail.open_folder(SENT, cx));
        assert!(mail.read_with(cx, |mail, _| mail.found().is_empty()));
    }

    #[gpui::test]
    fn moving_a_message_opens_the_next(cx: &mut TestAppContext) {
        let (mail, cx) = open(cx, MailApp::new);
        let archive = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| {
                mail.update(cx, |mail, cx| {
                    mail.move_to(ARCHIVE, window, cx);
                    mail.open
                })
            })
        };
        assert_eq!(archive(cx), Some(1));
        mail.update(cx, |mail, cx| mail.open(4, cx));
        assert_eq!(archive(cx), Some(3), "after the last, the one before");
        cx.run_until_parked();
    }

    #[gpui::test]
    fn an_answer_goes_under_the_message(cx: &mut TestAppContext) {
        let (mail, cx) = open(cx, MailApp::new);
        mail.update(cx, |mail, cx| {
            mail.send(cx);
            assert!(mail.mails[0].replies.is_empty());
            mail.answer
                .update(cx, |answer, cx| answer.set_value(" Yes ", cx));
            mail.send(cx);
            assert_eq!(mail.mails[0].replies, ["Yes"]);
            assert!(mail.answer.read(cx).value().is_empty());
        });
    }
}
