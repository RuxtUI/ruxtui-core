use std::time::Duration;

use gpui::{
    App, ClickEvent, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString, Task,
    Window, div, prelude::*, px,
};
use ruxtui::{
    ActiveTheme, Avatar, Badge, BadgeVariant, Bubble, Button, ButtonVariant, Chart, ChartSeries,
    CopyButton, EmptyState, IconName, InputChange, Markdown, Message, MessageScroller, PromptInput,
    Shimmer, Sidebar, SidebarGroup, SidebarItem, Textarea, Toast, Trace, TraceStatus, TraceStep,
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

const NEW: &str = "New conversation";

const ANSWER: &str = "Most of the time goes to **one crate**. `images` takes 41 seconds, because \
    it builds a decoder for every format, and the project only opens PNG files.";

const FIX: &str = "Turn off what you do not use and the build drops from **74 to 38 seconds**:

- Set `default-features = false` in `images`
- Add only the `png` feature";

const REPLY: &str = "This is an example of an interface, so there is no model behind it.

In your application, each piece of the answer goes to `Markdown` as it arrives.";

/// A question written here, and how much of its answer arrived.
struct Turn {
    question: SharedString,
    arrived: usize,
}

/// A conversation with an assistant that shows what it did before it answers.
pub struct Assistant {
    chat: &'static str,
    message: Entity<Textarea>,
    sent: Vec<Turn>,
    answering: Option<Task<()>>,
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
            let ready = this.answering.is_none() && !text.trim().is_empty();
            if matches!(event, InputChange::Submit) && ready {
                message.update(cx, |message, cx| message.set_value("", cx));
                this.ask(text, cx);
            }
        })
        .detach();
        Self {
            chat: TODAY[0],
            message,
            sent: Vec::new(),
            answering: None,
            steps_open: false,
        }
    }

    fn show(&mut self, chat: &'static str, cx: &mut Context<Self>) {
        self.chat = chat;
        self.sent.clear();
        self.answering = None;
        cx.notify();
    }

    /// Adds the question and lets the answer arrive in pieces.
    fn ask(&mut self, question: SharedString, cx: &mut Context<Self>) {
        self.sent.push(Turn {
            question,
            arrived: 0,
        });
        self.answering = Some(cx.spawn(async move |this, cx| {
            let executor = cx.background_executor().clone();
            executor.timer(Duration::from_millis(600)).await;
            while let Ok(true) = this.update(cx, |this, cx| this.receive(cx)) {
                executor.timer(Duration::from_millis(40)).await;
            }
        }));
        cx.notify();
    }

    /// Shows a little more of the answer. Returns false at its end.
    fn receive(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let Some(turn) = self.sent.last_mut() else {
            return false;
        };
        turn.arrived = REPLY.floor_char_boundary(turn.arrived + 6);
        let more = turn.arrived < REPLY.len();
        if !more {
            self.answering = None;
        }
        more
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Sidebar {
        let chats = |names: [&'static str; 3]| {
            names.map(|name| {
                SidebarItem::new(name, name)
                    .active(self.chat == name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.show(name, cx);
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
                    .w_full()
                    .on_click(cx.listener(|this, _, _, cx| this.show(NEW, cx))),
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

    /// The question and the answer that are there from the start.
    fn first_turn(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(
                Message::new("question", "You")
                    .outgoing(true)
                    .bubble(Bubble::new(
                        "Every build takes more than a minute. Can you find out why?",
                    ))
                    .footer("09:41"),
            )
            .child(self.answer(cx))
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
                                .on_click(not_here)
                        }),
                    ),
            )
    }
}

fn not_here(_: &ClickEvent, window: &mut Window, cx: &mut App) {
    Toast::new("This example only answers messages").show(window, cx);
}

impl Render for Assistant {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().colors.border;
        let sent = self.sent.iter().enumerate().map(|(index, turn)| {
            div()
                .flex()
                .flex_col()
                .gap(space::LG)
                .child(
                    Message::new(("sent", index), "You")
                        .outgoing(true)
                        .bubble(Bubble::new(turn.question.clone())),
                )
                .child(if turn.arrived == 0 {
                    Shimmer::new(("thinking", index), "Thinking").into_any_element()
                } else {
                    Markdown::new(("reply", index), &REPLY[..turn.arrived]).into_any_element()
                })
        });
        let first = match self.chat {
            chat if chat == TODAY[0] => Some(self.first_turn(cx).into_any_element()),
            _ if self.sent.is_empty() => Some(
                EmptyState::new("Ask about your project")
                    .icon(IconName::MessageCircle)
                    .into_any_element(),
            ),
            _ => None,
        };
        let conversation = div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .w_full()
            .max_w(px(680.))
            .mx_auto()
            .children(first)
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
                                .size(ControlSize::Sm)
                                .on_click(not_here),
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
                            PromptInput::new(self.message.clone())
                                .running(self.answering.is_some())
                                .on_stop({
                                    let this = cx.entity().downgrade();
                                    move |_, cx| {
                                        let stop = |this: &mut Self, cx: &mut Context<Self>| {
                                            this.answering = None;
                                            cx.notify();
                                        };
                                        this.update(cx, stop).ok();
                                    }
                                })
                                .leading(
                                    Button::icon_only("attach", "Add a file", IconName::Paperclip)
                                        .variant(ButtonVariant::Ghost)
                                        .on_click(not_here),
                                ),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn an_answer_arrives_in_pieces(cx: &mut TestAppContext) {
        let (assistant, cx) = open(cx, Assistant::new);
        assistant.update(cx, |assistant, cx| assistant.ask("Why?".into(), cx));
        cx.run_until_parked();
        assert_eq!(assistant.read_with(cx, |this, _| this.sent[0].arrived), 0);
        cx.executor().advance_clock(Duration::from_millis(700));
        cx.run_until_parked();
        let arrived = assistant.read_with(cx, |this, _| this.sent[0].arrived);
        assert!(arrived > 0 && arrived < REPLY.len());
        for _ in 0..REPLY.len() {
            cx.executor().advance_clock(Duration::from_millis(40));
            cx.run_until_parked();
        }
        assistant.read_with(cx, |this, _| {
            assert_eq!(this.sent[0].arrived, REPLY.len());
            assert!(this.answering.is_none());
        });
    }

    #[gpui::test]
    fn another_conversation_starts_empty(cx: &mut TestAppContext) {
        let (assistant, cx) = open(cx, Assistant::new);
        assistant.update(cx, |assistant, cx| {
            assistant.ask("Why?".into(), cx);
            assistant.show(NEW, cx);
            assert!(assistant.sent.is_empty() && assistant.answering.is_none());
        });
        cx.run_until_parked();
    }
}
