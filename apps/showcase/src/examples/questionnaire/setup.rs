use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Question, Questionnaire, QuestionnaireFinish};

pub struct Example {
    questions: Entity<Questionnaire>,
    finished: bool,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let questions = cx.new(|cx| {
            Questionnaire::new(
                "New project",
                [
                    Question::new("What do you want to make?")
                        .choice_with("Desktop application", "For Windows, macOS and Linux")
                        .choice_with("Command line tool", "Without a window")
                        .other("Something else"),
                    Question::new("What does it need?")
                        .description("Choose as many as you want.")
                        .choice("Accounts")
                        .choice("Files")
                        .choice("Notifications")
                        .multiple(true)
                        .optional(true),
                    Question::new("What is its name?").other("Name"),
                ],
                cx,
            )
        });
        cx.subscribe(
            &questions,
            |this, questions, _: &QuestionnaireFinish, cx| {
                this.finished = true;
                questions.update(cx, |questions, cx| questions.restart(cx));
                cx.notify();
            },
        )
        .detach();
        Self {
            questions,
            finished: false,
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .max_w(px(420.))
            .child(self.questions.clone())
            .children(self.finished.then_some("The project is ready."))
    }
}
