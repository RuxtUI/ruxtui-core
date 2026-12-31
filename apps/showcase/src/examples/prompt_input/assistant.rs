use std::{path::PathBuf, time::Duration};

use gpui::{Context, Entity, IntoElement, Render, Task, Window, div, prelude::*, px};
use ruxtui::{
    Attachment, Button, ButtonVariant, IconName, InputChange, PromptInput, Shimmer, Textarea,
};

pub struct Example {
    message: Entity<Textarea>,
    files: Vec<PathBuf>,
    answer: Option<Task<()>>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| {
            Textarea::new("Message", cx)
                .placeholder("Ask anything")
                .max_rows(6)
        });
        cx.subscribe(&message, |this, _, event, cx| {
            if matches!(event, InputChange::Submit) {
                this.send(cx);
            }
        })
        .detach();
        Self {
            message,
            files: vec!["quarterly-report.pdf".into()],
            answer: None,
        }
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        self.files.clear();
        self.message
            .update(cx, |message, cx| message.set_value("", cx));
        self.answer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(4)).await;
            this.update(cx, |this, cx| {
                this.answer = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.files.iter().enumerate().map(|(index, path)| {
            Attachment::new(("file", index), path.display().to_string()).on_remove(cx.listener(
                move |this, _, _, cx| {
                    this.files.remove(index);
                    cx.notify();
                },
            ))
        });
        let stop = cx.listener(|this, _: &(), _, cx| {
            this.answer = None;
            cx.notify();
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .max_w(px(480.))
            .children(
                self.answer
                    .is_some()
                    .then(|| Shimmer::new("thinking", "Thinking...").text_sm()),
            )
            .child(
                PromptInput::new(self.message.clone())
                    .attachments(files)
                    .leading(
                        Button::icon_only("attach", "Add a file", IconName::Paperclip)
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.files.push("notes.txt".into());
                                cx.notify();
                            })),
                    )
                    .running(self.answer.is_some())
                    .on_stop(move |window, cx| stop(&(), window, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn sends_and_waits_for_the_answer(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        let field = example.read_with(cx, |example, _| example.message.clone());
        cx.update(|window, cx| window.focus(&gpui::Focusable::focus_handle(&field, cx), cx));
        cx.simulate_keystrokes("h i enter");
        example.read_with(cx, |example, cx| {
            assert!(example.answer.is_some() && example.files.is_empty());
            assert_eq!(example.message.read(cx).value(), "");
        });
        cx.executor().advance_clock(Duration::from_secs(5));
        cx.run_until_parked();
        example.read_with(cx, |example, _| assert!(example.answer.is_none()));
    }
}
