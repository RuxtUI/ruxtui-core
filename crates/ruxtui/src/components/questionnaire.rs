use std::iter;

use gpui::{
    App, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, ParentElement, Render, Role, SharedString, Stateful, Styled, Toggled, Window,
    div, prelude::*, px, rems,
};

use super::{Button, ButtonVariant, Input, InputChange, checkbox, focus, radio_group};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

/// Question of a [`Questionnaire`].
///
/// ```
/// # use ruxtui::Question;
/// Question::new("How do you want to pay?")
///     .choice("Card")
///     .choice_with("Invoice", "For companies only")
///     .other("Something else");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    title: SharedString,
    description: Option<SharedString>,
    choices: Vec<(SharedString, Option<SharedString>)>,
    other: Option<SharedString>,
    multiple: bool,
    optional: bool,
}

impl Question {
    /// Creates a question that needs one answer.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            choices: Vec::new(),
            other: None,
            multiple: false,
            optional: false,
        }
    }

    /// Adds quiet text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Adds a choice.
    pub fn choice(mut self, label: impl Into<SharedString>) -> Self {
        self.choices.push((label.into(), None));
        self
    }

    /// Adds a choice with quiet text under it.
    pub fn choice_with(
        mut self,
        label: impl Into<SharedString>,
        description: impl Into<SharedString>,
    ) -> Self {
        self.choices.push((label.into(), Some(description.into())));
        self
    }

    /// Adds a field for an answer in the words of the user. Without choices, it is the
    /// only answer.
    pub fn other(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.other = Some(placeholder.into());
        self
    }

    /// Accepts more than one choice.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Lets the user go on without an answer.
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }
}

/// What the user answered to a [`Question`]. Both are empty when they skipped it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// Index of each choice, in order.
    pub choices: Vec<usize>,
    /// Answer in the words of the user.
    pub text: SharedString,
}

impl Answer {
    fn is_empty(&self) -> bool {
        self.choices.is_empty() && self.text.trim().is_empty()
    }
}

/// Emitted by a [`Questionnaire`] after the last question, with an answer for each one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionnaireFinish(pub Vec<Answer>);

/// Texts of a [`Questionnaire`], for other languages.
#[derive(Clone, Debug)]
pub struct QuestionnaireNames {
    /// Goes back.
    pub previous: SharedString,
    /// Goes on with an answer.
    pub next: SharedString,
    /// Goes on without an answer.
    pub skip: SharedString,
    /// Goes on from the last question.
    pub finish: SharedString,
    /// Where the user is, from the number of the question and how many there are.
    pub progress: fn(usize, usize) -> SharedString,
}

impl Default for QuestionnaireNames {
    fn default() -> Self {
        Self {
            previous: "Previous".into(),
            next: "Next".into(),
            skip: "Skip".into(),
            finish: "Finish".into(),
            progress: |question, count| format!("Question {question} of {count}").into(),
        }
    }
}

/// Short questions, one at a time.
///
/// The keys 1 to 9 pick a choice. It is a view: create it once with `cx.new` and keep the
/// [`Entity`]. It emits [`QuestionnaireFinish`].
///
/// ```
/// # use gpui::{App, AppContext, Entity};
/// # use ruxtui::{Question, Questionnaire};
/// # fn example(cx: &mut App) -> Entity<Questionnaire> {
/// cx.new(|cx| {
///     Questionnaire::new(
///         "Set up",
///         [
///             Question::new("What do you want to make?").choice("A site").choice("An app"),
///             Question::new("What is its name?").other("Name").optional(true),
///         ],
///         cx,
///     )
/// })
/// # }
/// ```
pub struct Questionnaire {
    label: SharedString,
    questions: Vec<Question>,
    answers: Vec<Answer>,
    /// The field of each question that has one.
    fields: Vec<Option<Entity<Input>>>,
    current: usize,
    names: QuestionnaireNames,
    focus: FocusHandle,
    /// Whether the next frame moves the focus to the first answer.
    focus_answer: bool,
}

impl EventEmitter<QuestionnaireFinish> for Questionnaire {}

impl Questionnaire {
    /// Creates it at the first question. `label` is the name announced by screen readers.
    pub fn new(
        label: impl Into<SharedString>,
        questions: impl IntoIterator<Item = Question>,
        cx: &mut Context<Self>,
    ) -> Self {
        let questions: Vec<_> = questions.into_iter().collect();
        let fields = questions
            .iter()
            .enumerate()
            .map(|(index, question)| {
                let placeholder = question.other.clone()?;
                let field = cx
                    .new(|cx| Input::new(placeholder.clone(), cx).placeholder(placeholder.clone()));
                cx.subscribe(&field, move |this, _, event, cx| match event {
                    InputChange::Change(text) => this.write(index, text.clone(), cx),
                    InputChange::Submit => this.next(cx),
                })
                .detach();
                Some(field)
            })
            .collect();
        Self {
            label: label.into(),
            answers: vec![Answer::default(); questions.len()],
            questions,
            fields,
            current: 0,
            names: QuestionnaireNames::default(),
            focus: cx.focus_handle(),
            focus_answer: false,
        }
    }

    /// Changes the texts, for other languages.
    pub fn names(mut self, names: QuestionnaireNames) -> Self {
        self.names = names;
        self
    }

    /// Index of the question on screen.
    pub fn current(&self) -> usize {
        self.current
    }

    /// Answers so far, one for each question.
    pub fn answers(&self) -> &[Answer] {
        &self.answers
    }

    /// Goes back to the first question and forgets the answers.
    pub fn restart(&mut self, cx: &mut Context<Self>) {
        self.current = 0;
        self.answers.fill(Answer::default());
        for field in self.fields.iter().flatten() {
            field.update(cx, |field, cx| field.set_value("", cx));
        }
        cx.notify();
    }

    fn write(&mut self, question: usize, text: SharedString, cx: &mut Context<Self>) {
        let answer = &mut self.answers[question];
        if !self.questions[question].multiple && !text.is_empty() {
            answer.choices.clear();
        }
        answer.text = text;
        cx.notify();
    }

    fn choose(&mut self, choice: usize, cx: &mut Context<Self>) {
        let answer = &mut self.answers[self.current];
        if self.questions[self.current].multiple {
            match answer.choices.binary_search(&choice) {
                Ok(place) => {
                    answer.choices.remove(place);
                }
                Err(place) => answer.choices.insert(place, choice),
            }
        } else {
            answer.choices = vec![choice];
            answer.text = SharedString::default();
            if let Some(field) = &self.fields[self.current] {
                field.update(cx, |field, cx| field.set_value("", cx));
            }
        }
        cx.notify();
    }

    fn can_go_on(&self) -> bool {
        self.questions[self.current].optional || !self.answers[self.current].is_empty()
    }

    fn next(&mut self, cx: &mut Context<Self>) {
        if !self.can_go_on() {
            return;
        }
        if self.current + 1 == self.questions.len() {
            cx.emit(QuestionnaireFinish(self.answers.clone()));
        } else {
            self.go_to(self.current + 1, cx);
        }
    }

    fn go_to(&mut self, question: usize, cx: &mut Context<Self>) {
        self.current = question;
        self.focus_answer = true;
        cx.notify();
    }

    /// The keys 1 to 9 pick a choice, except while the user writes.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let writing = self.fields[self.current]
            .as_ref()
            .is_some_and(|field| field.focus_handle(cx).is_focused(window));
        if writing || event.keystroke.modifiers.modified() {
            return;
        }
        let Ok(number) = event.keystroke.key.parse::<usize>() else {
            return;
        };
        if (1..=self.questions[self.current].choices.len().min(9)).contains(&number) {
            self.choose(number - 1, cx);
            cx.stop_propagation();
        }
    }

    fn choices(&self, window: &mut Window, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let question = &self.questions[self.current];
        let selected = &self.answers[self.current].choices;
        let count = question.choices.len();
        let ids = (0..count).map(|index| choice_id(self.current, index));
        let handles = if question.multiple {
            ids.map(|id| focus::handle(&id, window, cx)).collect()
        } else {
            focus::roving(ids, selected.first().copied().unwrap_or(0), window, cx)
        };
        if self.focus_answer
            && let Some(first) = handles.first().cloned()
        {
            let handle = selected
                .first()
                .map_or(first, |index| handles[*index].clone());
            window.defer(cx, move |window, cx| window.focus(&handle, cx));
        }

        let theme = cx.theme();
        let colors = &theme.colors;
        let radius = theme.radius;
        let role = if question.multiple {
            Role::CheckBox
        } else {
            Role::RadioButton
        };
        let rows: Vec<_> = iter::zip(&question.choices, &handles)
            .enumerate()
            .map(|(index, ((label, description), handle))| {
                let checked = selected.contains(&index);
                let toggled = if checked {
                    Toggled::True
                } else {
                    Toggled::False
                };
                let focus_visible = focus::is_visible(handle, window);
                let mark = if question.multiple {
                    checkbox::indicator(toggled, false, cx).into_any_element()
                } else {
                    radio_group::indicator(checked, false, cx).into_any_element()
                };
                let hover = colors.muted.opacity(0.5);
                let row = div()
                    .id(choice_id(self.current, index))
                    .debug_selector(move || format!("ruxtui-question-choice-{index}"))
                    .role(role)
                    .aria_label(label.clone())
                    .aria_toggled(toggled)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .when_some(description.clone(), |this, text| {
                        this.aria_description(text)
                    })
                    .relative()
                    .flex()
                    .items_start()
                    .gap(rems(0.625))
                    .px(space::MD)
                    .py(rems(0.625))
                    .rounded(radius)
                    .border_1()
                    .border_color(if focus_visible {
                        colors.ring
                    } else if checked {
                        colors.primary.opacity(0.4)
                    } else {
                        colors.input
                    })
                    .map(|this| {
                        if checked {
                            this.bg(colors.muted)
                        } else {
                            this.hover(move |style| style.bg(hover))
                        }
                    })
                    .when(focus_visible, |this| {
                        this.child(focus::ring(colors.ring.opacity(0.5), radius))
                    })
                    .cursor_pointer()
                    .child(div().flex_none().mt(px(2.)).child(mark))
                    .child(
                        div().flex_1().min_w_0().child(label.clone()).children(
                            description
                                .clone()
                                .map(|text| div().text_color(colors.muted_foreground).child(text)),
                        ),
                    )
                    .when(index < 9, |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(rems(1.25))
                                .rounded(theme.radius_sm())
                                .border_1()
                                .border_color(colors.input)
                                .text_token(text::XS)
                                .text_color(colors.muted_foreground)
                                .child((index + 1).to_string()),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(index, cx)));
                focus::track(row, handle, cx)
            })
            .collect();

        div()
            .id("choices")
            .role(if question.multiple {
                Role::Group
            } else {
                Role::RadioGroup
            })
            .aria_label(question.title.clone())
            .flex()
            .flex_col()
            .gap(space::SM)
            .when(!question.multiple, |this| {
                this.on_key_down(cx.listener(move |this, event, window, cx| {
                    if let Some(index) = focus::rove(&handles, event, window, cx) {
                        this.choose(index, cx);
                    }
                }))
            })
            .children(rows)
    }
}

fn choice_id(question: usize, choice: usize) -> ElementId {
    ("ruxtui-question-choice", (question * 1000 + choice) as u64).into()
}

impl Focusable for Questionnaire {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Questionnaire {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .id(("ruxtui-questionnaire", cx.entity_id()))
            .role(Role::Group)
            .aria_label(self.label.clone())
            .track_focus(&self.focus)
            .w_full()
            .text_token(text::BASE);
        if self.questions.is_empty() {
            return root;
        }
        let choices = self.choices(window, cx);
        let question = &self.questions[self.current];
        let field = self.fields[self.current].clone();
        if self.focus_answer
            && question.choices.is_empty()
            && let Some(field) = &field
        {
            let handle = field.focus_handle(cx);
            window.defer(cx, move |window, cx| window.focus(&handle, cx));
        }
        self.focus_answer = false;

        let question = &self.questions[self.current];
        let colors = &cx.theme().colors;
        let count = self.questions.len();
        let last = self.current + 1 == count;
        let skips = question.optional && self.answers[self.current].is_empty();
        let next = if skips && !last {
            &self.names.skip
        } else if last {
            &self.names.finish
        } else {
            &self.names.next
        };
        root.flex()
            .flex_col()
            .gap(space::LG)
            .on_key_down(cx.listener(Self::on_key_down))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::XS)
                    .when(count > 1, |this| {
                        this.child(
                            div()
                                .text_token(text::XS)
                                .font_weight(weight::MEDIUM)
                                .text_color(colors.muted_foreground)
                                .child((self.names.progress)(self.current + 1, count)),
                        )
                    })
                    .child(
                        div()
                            .text_token(text::LG)
                            .font_weight(weight::MEDIUM)
                            .child(question.title.clone()),
                    )
                    .children(
                        question
                            .description
                            .clone()
                            .map(|text| div().text_color(colors.muted_foreground).child(text)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::SM)
                    .when(!question.choices.is_empty(), |this| this.child(choices))
                    .children(field),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .when(self.current > 0, |this| {
                        this.child(
                            Button::new("previous", self.names.previous.clone())
                                .variant(ButtonVariant::Outline)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.go_to(this.current - 1, cx);
                                })),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .debug_selector(|| "ruxtui-question-next".into())
                            .child(
                                Button::new("next", next.clone())
                                    .variant(if skips {
                                        ButtonVariant::Ghost
                                    } else {
                                        ButtonVariant::Primary
                                    })
                                    .disabled(!self.can_go_on())
                                    .on_click(cx.listener(|this, _, _, cx| this.next(cx))),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{click, draw, press};

    const NEXT: &str = "ruxtui-question-next";
    const SECOND: &str = "ruxtui-question-choice-1";

    type Finished = Rc<RefCell<Option<Vec<Answer>>>>;

    fn open(
        cx: &mut TestAppContext,
        questions: Vec<Question>,
    ) -> (Entity<Questionnaire>, Finished, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let view = cx.new(|cx| {
            Questionnaire::new("Set up", questions, cx).names(QuestionnaireNames::default())
        });
        let finished = Finished::default();
        let state = finished.clone();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, QuestionnaireFinish(answers), _| {
                *state.borrow_mut() = Some(answers.clone());
            })
            .detach();
        });
        let shown = view.clone();
        let cx = draw(cx, move || div().w(px(400.)).child(shown.clone()));
        (view, finished, cx)
    }

    fn answer(choices: &[usize], text: &'static str) -> Answer {
        Answer {
            choices: choices.to_vec(),
            text: text.into(),
        }
    }

    fn project() -> Question {
        Question::new("What do you want to make?")
            .description("You can change it later.")
            .choice_with("A site", "With pages")
            .choice("An app")
            .other("Something else")
    }

    #[gpui::test]
    fn asks_one_question_at_a_time(cx: &mut TestAppContext) {
        let name = Question::new("What is its name?")
            .other("Name")
            .optional(true);
        let (view, finished, cx) = open(cx, vec![project(), name]);
        click(cx, NEXT);
        assert_eq!(
            view.read_with(cx, |view, _| view.current()),
            0,
            "it needs an answer"
        );

        click(cx, SECOND);
        click(cx, NEXT);
        assert_eq!(view.read_with(cx, |view, _| view.current()), 1);
        press(cx, "r u x enter");
        let expected = [answer(&[1], ""), answer(&[], "rux")];
        assert_eq!(finished.borrow().as_deref(), Some(&expected[..]));

        view.update(cx, |view, cx| view.restart(cx));
        view.read_with(cx, |view, _| {
            assert_eq!(view.current(), 0);
            assert!(view.answers().iter().all(Answer::is_empty));
        });
    }

    #[gpui::test]
    fn goes_back_with_the_answers(cx: &mut TestAppContext) {
        let (view, _, cx) = open(cx, vec![project().optional(true), project()]);
        press(cx, "tab 1 down");
        assert_eq!(
            view.read_with(cx, |view, _| view.answers()[0].clone()),
            answer(&[1], "")
        );
        click(cx, NEXT);
        click(cx, SECOND);
        press(cx, "tab tab enter");
        view.read_with(cx, |view, _| {
            assert_eq!(view.current(), 0);
            assert_eq!(view.answers(), [answer(&[1], ""), answer(&[1], "")]);
        });
    }

    #[gpui::test]
    fn own_words_replace_a_single_choice(cx: &mut TestAppContext) {
        let (view, _, cx) = open(cx, vec![project()]);
        press(cx, "tab 2 tab 1");
        let read =
            |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.answers()[0].clone());
        assert_eq!(read(cx), answer(&[], "1"));
        click(cx, SECOND);
        assert_eq!(read(cx), answer(&[1], ""));
    }

    #[gpui::test]
    fn accepts_several_choices(cx: &mut TestAppContext) {
        let (view, _, cx) = open(cx, vec![project().multiple(true)]);
        press(cx, "tab 2 space 9 ctrl-1 x");
        let read =
            |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.answers()[0].clone());
        assert_eq!(read(cx), answer(&[0, 1], ""));
        click(cx, SECOND);
        press(cx, "tab a");
        assert_eq!(read(cx), answer(&[0], "a"));
    }

    #[gpui::test]
    fn shows_nothing_without_questions(cx: &mut TestAppContext) {
        let (view, _, cx) = open(cx, Vec::new());
        assert!(cx.debug_bounds(NEXT).is_none());
        assert!(view.read_with(cx, |view, _| view.answers().is_empty()));
    }
}
