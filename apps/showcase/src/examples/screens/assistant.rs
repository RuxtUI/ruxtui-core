use std::time::Duration;

use gpui::{
    Context, Entity, IntoElement, Render, SharedString, Task, Window, div, prelude::*, px, rems,
};
use ruxtui::{
    ActiveTheme, Bubble, BubbleVariant, Button, ButtonVariant, CopyButton, Heading, HeadingLevel,
    Icon, IconName, InputChange, Item, ItemVariant, Markdown, Message, MessageScroller,
    PromptInput, Select, Shimmer, Sidebar, SidebarGroup, SidebarItem, SidebarTrigger, Textarea,
    Trace, TraceStatus, TraceStep,
    tokens::{ControlSize, TextToken as _, space, text},
};

/// Under this width, the names of the conversations leave the screen.
const NARROW: f32 = 1000.;

const MODELS: [&str; 3] = ["Fast", "Balanced", "Careful"];

const OWNERSHIP: &str = r#"Every value in Rust has **one owner**. When the owner goes away, the value does too, so nothing has to clean the memory while the program runs.

Passing a value to a function gives it away:

```rust
let name = String::from("Ana");
greet(name);
// `name` belongs to `greet` now.
```

To use it again, lend it:

| You write | The function can |
|---|---|
| `greet(&name)` | Read it |
| `greet(&mut name)` | Read and change it |

There can be many readers, or **one** writer, and never both at the same time."#;

const NAMES: &str = r#"Some ideas for a notes application:

1. **Margin**, for what goes beside the text
2. **Leaflet**, small and easy to open
3. **Inkwell**, where the writing starts

My favorite is *Margin*: it is short, and it says what the application is for. Look for the name in the stores before you decide."#;

const TRIP: &str = r#"Two days in Porto, without a rush:

**Saturday**

- [ ] The river in the morning, before it gets busy
- [ ] Lunch at the market
- [ ] The bridge at the end of the day

**Sunday**

- [ ] The old bookshop, as soon as it opens
- [ ] The gardens, with the view of the river

Take comfortable shoes: the city has many hills."#;

const OTHER: &str = r#"This is an example of an interface, so there is no model behind it and I cannot answer that.

In your application, each piece of the answer goes to the `Markdown` component as it arrives. **Text**, lists, tables and `code` already show while they are not complete."#;

const SUGGESTIONS: [(&str, &str, IconName); 3] = [
    (
        "Explain ownership in Rust",
        "With a short example",
        IconName::Code,
    ),
    (
        "Names for a notes application",
        "Short and easy to say",
        IconName::Lightbulb,
    ),
    ("Plan two days in Porto", "Without a rush", IconName::Map),
];

fn answer_to(question: &str) -> &'static str {
    let question = question.to_lowercase();
    let has = |word| question.contains(word);
    if has("ownership") || has("rust") {
        OWNERSHIP
    } else if has("name") {
        NAMES
    } else if has("porto") || has("trip") {
        TRIP
    } else {
        OTHER
    }
}

struct Turn {
    question: SharedString,
    answer: &'static str,
    /// How much of the answer has arrived, in bytes.
    arrived: usize,
    /// Whether the steps before the answer are open.
    steps: bool,
}

struct Conversation {
    title: SharedString,
    turns: Vec<Turn>,
}

fn conversation(question: &'static str) -> Conversation {
    let answer = answer_to(question);
    Conversation {
        title: question.into(),
        turns: vec![Turn {
            question: question.into(),
            answer,
            arrived: answer.len(),
            steps: false,
        }],
    }
}

/// An assistant: conversations, answers that arrive in pieces and the steps behind them.
pub struct Assistant {
    conversations: Vec<Conversation>,
    /// The last one is the newest.
    open: usize,
    question: Entity<Textarea>,
    model: usize,
    /// Brings the answer in pieces. Dropping it stops the answer.
    answering: Option<Task<()>>,
    /// What the user chose, instead of what the width of the window asks for.
    collapsed: Option<bool>,
}

impl Assistant {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let question = cx.new(|cx| {
            Textarea::new("Message", cx)
                .placeholder("Ask anything")
                .max_rows(6)
        });
        cx.subscribe(&question, |this, _, event, cx| {
            if *event == InputChange::Submit {
                let text = this.question.read(cx).value().trim().to_owned();
                this.ask(text.into(), cx);
            }
        })
        .detach();
        Self {
            conversations: [
                "Plan two days in Porto",
                "Names for a notes application",
                "Explain ownership in Rust",
            ]
            .map(conversation)
            .into(),
            open: 2,
            question,
            model: 1,
            answering: None,
            collapsed: None,
        }
    }

    fn start_new(&mut self, cx: &mut Context<Self>) {
        self.stop(cx);
        if self
            .conversations
            .last()
            .is_none_or(|last| !last.turns.is_empty())
        {
            self.conversations.push(Conversation {
                title: "New conversation".into(),
                turns: Vec::new(),
            });
        }
        self.open = self.conversations.len() - 1;
        cx.notify();
    }

    fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        self.stop(cx);
        self.open = index;
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.answering = None;
        cx.notify();
    }

    fn ask(&mut self, question: SharedString, cx: &mut Context<Self>) {
        if question.is_empty() || self.answering.is_some() {
            return;
        }
        self.question
            .update(cx, |field, cx| field.set_value("", cx));
        let answer = answer_to(&question);
        let conversation = &mut self.conversations[self.open];
        if conversation.turns.is_empty() {
            conversation.title = question.clone();
        }
        conversation.turns.push(Turn {
            question,
            answer,
            arrived: 0,
            steps: true,
        });
        self.answering = Some(cx.spawn(async move |this, cx| {
            let executor = cx.background_executor().clone();
            executor.timer(Duration::from_millis(900)).await;
            loop {
                executor.timer(Duration::from_millis(40)).await;
                match this.update(cx, |this, cx| this.receive(cx)) {
                    Ok(true) => {}
                    _ => return,
                }
            }
        }));
        cx.notify();
    }

    /// Shows a little more of the answer. Returns false at its end.
    fn receive(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let turn = self.conversations[self.open].turns.last_mut();
        let Some(turn) = turn else { return false };
        turn.steps = false;
        let next = turn.arrived + 9;
        turn.arrived = (next.min(turn.answer.len())..=turn.answer.len())
            .find(|at| turn.answer.is_char_boundary(*at))
            .unwrap_or(turn.answer.len());
        if turn.arrived < turn.answer.len() {
            return true;
        }
        self.answering = None;
        false
    }

    fn history(&self, collapsed: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self
            .conversations
            .iter()
            .enumerate()
            .rev()
            .map(|(index, conversation)| {
                SidebarItem::new(("conversation", index), conversation.title.clone())
                    .icon(IconName::MessageSquare)
                    .active(self.open == index)
                    .on_click(cx.listener(move |this, _, _, cx| this.open(index, cx)))
            });
        let new = if collapsed {
            Button::icon_only("new", "New conversation", IconName::Plus).size(ControlSize::Sm)
        } else {
            Button::new("new", "New conversation")
                .icon(IconName::Plus)
                .w_full()
        };
        Sidebar::new("history", "Conversations")
            .collapsed(collapsed)
            .header(
                new.variant(ButtonVariant::Outline)
                    .on_click(cx.listener(|this, _, _, cx| this.start_new(cx))),
            )
            .groups([SidebarGroup::new("Today").items(items)])
    }

    fn header(&self, collapsed: bool, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(space::SM)
            .h(px(52.))
            .px(space::MD)
            .border_b_1()
            .border_color(cx.theme().colors.border)
            .child(
                SidebarTrigger::new("toggle", "Conversations")
                    .collapsed(collapsed)
                    .on_change(cx.listener(|this, collapsed: &bool, _, cx| {
                        this.collapsed = Some(*collapsed);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.conversations[self.open].title.clone()),
            )
            .child(
                div().w(px(130.)).child(
                    Select::new("model", "Model")
                        .size(ControlSize::Sm)
                        .options(MODELS)
                        .selected(Some(self.model))
                        .on_change(cx.listener(|this, model: &usize, _, cx| {
                            this.model = *model;
                            cx.notify();
                        })),
                ),
            )
    }

    fn turn(&self, index: usize, turn: &Turn, cx: &mut Context<Self>) -> [gpui::AnyElement; 2] {
        let last = index + 1 == self.conversations[self.open].turns.len();
        let thinking = last && self.answering.is_some() && turn.arrived == 0;
        let steps = Trace::new(("steps", index), "What was done").steps([
            TraceStep::new("read", "Read the question").status(TraceStatus::Done),
            TraceStep::new("write", "Write the answer")
                .description(format!("{} model", MODELS[self.model]))
                .status(if thinking {
                    TraceStatus::Running
                } else {
                    TraceStatus::Done
                }),
        ]);
        let answer = SharedString::from(&turn.answer[..turn.arrived]);
        let toggle = Button::new(("show-steps", index), "Steps")
            .trailing_icon(if turn.steps {
                IconName::ChevronUp
            } else {
                IconName::ChevronDown
            })
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .on_click(cx.listener(move |this, _, _, cx| {
                let turn = &mut this.conversations[this.open].turns[index];
                turn.steps = !turn.steps;
                cx.notify();
            }));
        let question = Message::new(("question", index), "You")
            .outgoing(true)
            .bubble(Bubble::new(turn.question.clone()).variant(BubbleVariant::Secondary));
        let answer = div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .w_full()
            .when(turn.steps, |this| this.child(steps))
            .when(thinking, |this| {
                this.child(Shimmer::new(("thinking", index), "Thinking"))
            })
            .when(turn.arrived > 0, |this| {
                this.child(Markdown::new(("answer", index), answer))
            })
            .when(!thinking && turn.arrived == turn.answer.len(), |this| {
                this.child(
                    div()
                        .flex()
                        .gap(space::XS)
                        .child(CopyButton::new(("copy", index), turn.answer).size(ControlSize::Sm))
                        .child(toggle),
                )
            });
        [question.into_any_element(), answer.into_any_element()]
    }

    fn welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let suggestions = SUGGESTIONS.map(|(question, note, icon)| {
            Item::new(question, question)
                .description(note)
                .icon(icon)
                .variant(ItemVariant::Outline)
                .on_click(cx.listener(move |this, _, _, cx| this.ask(question.into(), cx)))
        });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap(space::XL)
            .p(space::XL)
            .child(Icon::new(IconName::Sparkles).size(rems(2.)))
            .child(Heading::new("welcome", "What are we going to do?").level(HeadingLevel::Two))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::SM)
                    .w_full()
                    .max_w(px(420.))
                    .children(suggestions),
            )
    }
}

impl Render for Assistant {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width < px(NARROW);
        let collapsed = self.collapsed.unwrap_or(narrow);
        let turns = &self.conversations[self.open].turns;
        let content = if turns.is_empty() {
            self.welcome(cx).into_any_element()
        } else {
            let turns: Vec<_> = turns
                .iter()
                .enumerate()
                .flat_map(|(index, turn)| self.turn(index, turn, cx))
                .collect();
            MessageScroller::new(("turns", self.open), "Conversation")
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::XL)
                        .w_full()
                        .max_w(px(720.))
                        .mx_auto()
                        .p(space::LG)
                        .children(turns),
                )
                .into_any_element()
        };
        let field = PromptInput::new(self.question.clone())
            .running(self.answering.is_some())
            .on_stop({
                let this = cx.weak_entity();
                move |_, cx| {
                    this.update(cx, |this, cx| this.stop(cx)).ok();
                }
            });
        div()
            .flex()
            .size_full()
            .child(self.history(collapsed, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.header(collapsed, cx))
                    .child(content)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .gap(space::SM)
                            .w_full()
                            .max_w(px(720.))
                            .mx_auto()
                            .px(space::LG)
                            .pb(space::MD)
                            .child(field)
                            .child(
                                div()
                                    .text_center()
                                    .text_token(text::XS)
                                    .text_color(cx.theme().colors.muted_foreground)
                                    .child("The answers of this example are always the same."),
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
        assistant.update(cx, |assistant, cx| {
            assistant.start_new(cx);
            assistant.ask("What time is it?".into(), cx);
            assistant.ask("Too soon".into(), cx);
        });
        let state = |cx: &mut gpui::VisualTestContext| {
            assistant.read_with(cx, |assistant, _| {
                let turns = &assistant.conversations[3].turns;
                (turns.len(), turns[0].arrived, assistant.answering.is_some())
            })
        };
        cx.run_until_parked();
        assert_eq!(state(cx), (1, 0, true));
        cx.executor().advance_clock(Duration::from_millis(900));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(40));
        cx.run_until_parked();
        assert_eq!(state(cx), (1, 9, true));
        assistant.update(cx, |assistant, cx| while assistant.receive(cx) {});
        cx.run_until_parked();
        assert_eq!(state(cx), (1, OTHER.len(), false));
    }

    #[gpui::test]
    fn another_conversation_stops_the_answer(cx: &mut TestAppContext) {
        let (assistant, cx) = open(cx, Assistant::new);
        assistant.update(cx, |assistant, cx| {
            assistant.start_new(cx);
            assistant.start_new(cx);
            assert_eq!(assistant.conversations.len(), 4, "an empty one is enough");
            assistant.ask("Names, please".into(), cx);
            assistant.open(0, cx);
            assert!(assistant.answering.is_none());
            assert_eq!(assistant.conversations[3].title, "Names, please");
        });
        cx.run_until_parked();
    }

    #[test]
    fn finds_an_answer() {
        assert_eq!(answer_to("A trip"), TRIP);
        assert_eq!(answer_to("Rust?"), OWNERSHIP);
        assert_eq!(answer_to("A name"), NAMES);
    }
}
