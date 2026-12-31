use gpui::{
    Context, Entity, FontWeight, IntoElement, Render, SharedString, Window, div, prelude::*, px,
};
use ruxtui::{
    ActiveTheme, Avatar, Badge, BadgeVariant, Bubble, Button, ButtonVariant, Chart, ChartSeries,
    CopyButton, IconName, InputChange, Markdown, Message, MessageScroller, PromptInput, Sidebar,
    SidebarGroup, SidebarItem, Textarea, Trace, TraceStatus, TraceStep,
    tokens::{ControlSize, space},
};

const TODAY: [&str; 3] = [
    "Why is the build slow?",
    "Names for a crate",
    "Review of the cart",
];
const BEFORE: [&str; 3] = [
    "Plan of the release",
    "Colors for charts",
    "Notes of the meeting",
];

const ANSWER: &str = "Most of the time goes to **one crate**. `images` takes 41 seconds, because \
    it builds a decoder for every format, and the project only opens PNG files.";

const FIX: &str = "Turn off what you do not use and the build drops from **74 to 38 seconds**:

- Set `default-features = false` in `images`
- Add only the `png` feature";

/// A conversation with an assistant that shows what it did before it answers.
pub struct Assistant {
    chat: &'static str,
    message: Entity<Textarea>,
    sent: Vec<SharedString>,
    steps_open: bool,
}

impl Assistant {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| {
            Textarea::new("Message", cx)
                .placeholder("Ask about your project")
                .max_rows(6)
        });
        cx.subscribe(&message, |this, message, event, cx| {
            let text = message.read(cx).value().clone();
            if matches!(event, InputChange::Submit) && !text.trim().is_empty() {
                this.sent.push(text);
                message.update(cx, |message, cx| message.set_value("", cx));
                cx.notify();
            }
        })
        .detach();
        Self {
            chat: TODAY[0],
            message,
            sent: Vec::new(),
            steps_open: false,
        }
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Sidebar {
        let chats = |names: [&'static str; 3]| {
            names.map(|name| {
                SidebarItem::new(name, name)
                    .active(self.chat == name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.chat = name;
                        cx.notify();
                    }))
            })
        };
        let groups = [
            SidebarGroup::new("Today").items(chats(TODAY)),
            SidebarGroup::new("Last week").items(chats(BEFORE)),
        ];
        Sidebar::new("chats", "Conversations")
            .header(
                Button::new("new", "New conversation")
                    .icon(IconName::SquarePen)
                    .variant(ButtonVariant::Outline)
                    .w_full(),
            )
            .groups(groups)
            .footer(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .p(space::XS)
                    .child(Avatar::new("ana", "Ana Souza"))
                    .child(div().flex_1().child("Ana Souza"))
                    .child(Badge::new("Pro").variant(BadgeVariant::Info)),
            )
    }

    fn steps(&self, cx: &mut Context<Self>) -> Trace {
        let files = [
            "Cargo.toml",
            "crates/images/Cargo.toml",
            "target/timings.html",
        ];
        Trace::new("steps", "How the answer was made")
            .step(
                TraceStep::new("read", "Read 3 files")
                    .icon(IconName::FileText)
                    .description("The manifests and the last report")
                    .open(self.steps_open)
                    .on_change(cx.listener(|this, open: &bool, _, cx| {
                        this.steps_open = *open;
                        cx.notify();
                    }))
                    .children(files.map(|file| div().py(px(1.)).child(file))),
            )
            .step(
                TraceStep::new("run", "Ran cargo build --timings")
                    .icon(IconName::Terminal)
                    .description("74 seconds")
                    .status(TraceStatus::Done),
            )
    }

    /// The answer: the steps, the text and a chart with the time of each crate.
    fn answer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (border, card, radius) = (theme.colors.border, theme.colors.card, theme.radius_xl());
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .w_full()
            .child(self.steps(cx))
            .child(Markdown::new("answer", ANSWER))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::MD)
                    .p(space::LG)
                    .border_1()
                    .border_color(border)
                    .rounded(radius)
                    .bg(card)
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child("Seconds to build each crate"),
                    )
                    .child(
                        Chart::new(
                            "crates",
                            "Seconds to build each crate",
                            ["images", "server", "models", "search", "shop"],
                        )
                        .series(ChartSeries::new("Now", [41., 13., 9., 7., 4.]))
                        .series(ChartSeries::new("After", [5., 13., 9., 7., 4.]))
                        .h(px(145.)),
                    ),
            )
            .child(Markdown::new("fix", FIX))
    }
}

impl Render for Assistant {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().colors.border;
        let sent = self.sent.iter().enumerate().map(|(index, text)| {
            Message::new(("sent", index), "You")
                .outgoing(true)
                .bubble(Bubble::new(text.clone()))
        });
        let answer = self.answer(cx);
        let conversation = div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .w_full()
            .max_w(px(680.))
            .mx_auto()
            .child(
                Message::new("question", "You")
                    .outgoing(true)
                    .bubble(Bubble::new(
                        "Every build takes more than a minute. Can you find out why?",
                    ))
                    .footer("09:41"),
            )
            .child(answer)
            .child(
                div()
                    .flex()
                    .gap(space::XS)
                    .child(
                        CopyButton::new("copy", format!("{ANSWER}\n\n{FIX}")).size(ControlSize::Sm),
                    )
                    .children(
                        [
                            ("good", "Good answer", IconName::ThumbsUp),
                            ("bad", "Bad answer", IconName::ThumbsDown),
                            ("again", "Answer again", IconName::RefreshCw),
                        ]
                        .map(|(id, label, icon)| {
                            Button::icon_only(id, label, icon)
                                .variant(ButtonVariant::Ghost)
                                .size(ControlSize::Sm)
                        }),
                    ),
            )
            .children(sent);

        div().flex().size_full().child(self.sidebar(cx)).child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space::SM)
                        .h(px(52.))
                        .px(space::LG)
                        .border_b_1()
                        .border_color(border)
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(self.chat),
                        )
                        .child(
                            Button::new("share", "Share")
                                .icon(IconName::Share)
                                .variant(ButtonVariant::Outline)
                                .size(ControlSize::Sm),
                        ),
                )
                .child(
                    MessageScroller::new("conversation", "Conversation")
                        .flex_1()
                        .min_h_0()
                        .px(space::XL)
                        .py(space::LG)
                        .child(conversation),
                )
                .child(
                    div()
                        .w_full()
                        .max_w(px(728.))
                        .mx_auto()
                        .px(space::XL)
                        .pb(space::LG)
                        .child(
                            PromptInput::new(self.message.clone()).leading(
                                Button::icon_only("attach", "Add a file", IconName::Paperclip)
                                    .variant(ButtonVariant::Ghost),
                            ),
                        ),
                ),
        )
    }
}