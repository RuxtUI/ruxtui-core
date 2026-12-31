use std::rc::Rc;

use gpui::{
    App, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement, Render, Role, SharedString, Styled, Subscription, Window, div, prelude::*, rems,
};

use super::{
    Button, Checkbox, Field, Input, InputChange, NumberInput, NumberInputChange, Select, Textarea,
    focus,
};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text},
};

/// Value of a field of a [`Form`].
#[derive(Clone, Debug, PartialEq)]
pub enum FormValue {
    /// What the user typed.
    Text(SharedString),
    /// A number.
    Number(f64),
    /// Position of the option, if the user picked one.
    Choice(Option<usize>),
    /// Whether the box is checked.
    Checked(bool),
}

impl FormValue {
    fn is_empty(&self) -> bool {
        match self {
            Self::Text(text) => text.trim().is_empty(),
            Self::Number(_) => false,
            Self::Choice(choice) => choice.is_none(),
            Self::Checked(checked) => !checked,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Text,
    LongText,
    Number { min: f64, max: f64, step: f64 },
    Choice(Vec<SharedString>),
    Checkbox,
}

type Check = Rc<dyn Fn(&FormValue) -> Option<SharedString>>;

/// Field of a [`Form`].
///
/// ```
/// # use ruxtui::{FormField, FormValue};
/// FormField::text("email", "Email")
///     .description("Only used to sign in.")
///     .required()
///     .check(|value| match value {
///         FormValue::Text(email) if !email.contains('@') => Some("Add an @".into()),
///         _ => None,
///     });
/// ```
#[derive(Clone)]
pub struct FormField {
    key: SharedString,
    label: SharedString,
    kind: Kind,
    value: FormValue,
    description: Option<SharedString>,
    placeholder: SharedString,
    required: bool,
    check: Option<Check>,
}

impl FormField {
    fn new(key: SharedString, label: SharedString, kind: Kind, value: FormValue) -> Self {
        Self {
            key,
            label,
            kind,
            value,
            description: None,
            placeholder: SharedString::default(),
            required: false,
            check: None,
        }
    }

    /// Creates a field for a line of text. The `key` finds its value in [`FormValues`].
    pub fn text(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let value = FormValue::Text(SharedString::default());
        Self::new(key.into(), label.into(), Kind::Text, value)
    }

    /// Creates a field for a text of several lines.
    pub fn long_text(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let value = FormValue::Text(SharedString::default());
        Self::new(key.into(), label.into(), Kind::LongText, value)
    }

    /// Creates a field for a number, in steps of 1 and without limits.
    pub fn number(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let kind = Kind::Number {
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.,
        };
        Self::new(key.into(), label.into(), kind, FormValue::Number(0.))
    }

    /// Creates a field that picks one of the options.
    pub fn choice<T: Into<SharedString>>(
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = T>,
    ) -> Self {
        let options = options.into_iter().map(Into::into).collect();
        let value = FormValue::Choice(None);
        Self::new(key.into(), label.into(), Kind::Choice(options), value)
    }

    /// Creates a checkbox. When [`required`](Self::required), the user has to check it.
    pub fn checkbox(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let value = FormValue::Checked(false);
        Self::new(key.into(), label.into(), Kind::Checkbox, value)
    }

    /// Sets the value it starts with. A value of another kind is ignored.
    pub fn value(mut self, value: FormValue) -> Self {
        if std::mem::discriminant(&self.value) == std::mem::discriminant(&value) {
            self.value = value;
        }
        self
    }

    /// Sets the limits and the step of a [`number`](Self::number). Other fields ignore it.
    pub fn range(mut self, min: f64, max: f64, step: f64) -> Self {
        if let Kind::Number { .. } = self.kind {
            self.kind = Kind::Number { min, max, step };
        }
        self
    }

    /// Adds help text under the control.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the text shown while there is no value.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Does not let the user leave it empty.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    /// Says what is wrong with a value, or `None` when it is right. It does not run for
    /// an empty text or an option that was not picked.
    pub fn check(mut self, check: impl Fn(&FormValue) -> Option<SharedString> + 'static) -> Self {
        self.check = Some(Rc::new(check));
        self
    }
}

/// Values of a [`Form`], by the key of each field.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FormValues(Vec<(SharedString, FormValue)>);

impl FormValues {
    /// Value of a field.
    pub fn get(&self, key: &str) -> Option<&FormValue> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    /// Text of a field, empty when there is no text field with this key.
    pub fn text(&self, key: &str) -> SharedString {
        match self.get(key) {
            Some(FormValue::Text(text)) => text.clone(),
            _ => SharedString::default(),
        }
    }

    /// Number of a field.
    pub fn number(&self, key: &str) -> Option<f64> {
        match self.get(key) {
            Some(FormValue::Number(number)) => Some(*number),
            _ => None,
        }
    }

    /// Position of the option that the user picked.
    pub fn choice(&self, key: &str) -> Option<usize> {
        match self.get(key) {
            Some(FormValue::Choice(choice)) => *choice,
            _ => None,
        }
    }

    /// Whether a checkbox is checked.
    pub fn is_checked(&self, key: &str) -> bool {
        self.get(key) == Some(&FormValue::Checked(true))
    }

    /// Every key with its value, in the order of the fields.
    pub fn iter(&self) -> impl Iterator<Item = (&SharedString, &FormValue)> {
        self.0.iter().map(|(key, value)| (key, value))
    }
}

/// Events emitted by a [`Form`]. Listen with `cx.subscribe`.
#[derive(Clone, Debug, PartialEq)]
pub enum FormEvent {
    /// The user changed the field with this key.
    Change(SharedString),
    /// The user sent the form, and every value is right.
    Submit(FormValues),
}

/// Texts of the interface of a [`Form`], to translate them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormNames {
    /// The button that sends the form.
    pub submit: SharedString,
    /// Error of a required field without a value.
    pub required: SharedString,
}

impl Default for FormNames {
    fn default() -> Self {
        Self {
            submit: "Submit".into(),
            required: "This field is required".into(),
        }
    }
}

enum Control {
    Text(Entity<Input>),
    LongText(Entity<Textarea>),
    Number(Entity<NumberInput>),
    Choice(Option<usize>),
    Checkbox(bool),
}

struct Entry {
    field: FormField,
    control: Control,
    /// Around the control, to move the focus into it.
    holder: FocusHandle,
    /// Error that came from the caller, until the user changes the field.
    error: Option<SharedString>,
    _changes: Option<Subscription>,
}

impl Entry {
    fn value(&self, cx: &App) -> FormValue {
        match &self.control {
            Control::Text(input) => FormValue::Text(input.read(cx).value().clone()),
            Control::LongText(input) => FormValue::Text(input.read(cx).value().clone()),
            Control::Number(input) => FormValue::Number(input.read(cx).value()),
            Control::Choice(choice) => FormValue::Choice(*choice),
            Control::Checkbox(checked) => FormValue::Checked(*checked),
        }
    }

    fn problem(&self, names: &FormNames, cx: &App) -> Option<SharedString> {
        let value = self.value(cx);
        if value.is_empty() && self.field.required {
            return Some(names.required.clone());
        }
        let nothing = value.is_empty() && !matches!(value, FormValue::Checked(_));
        self.field
            .check
            .as_ref()
            .filter(|_| !nothing)
            .and_then(|check| check(&value))
    }

    fn set_invalid(&self, invalid: bool, cx: &mut App) {
        match &self.control {
            Control::Text(input) => input.update(cx, |input, cx| input.set_invalid(invalid, cx)),
            Control::LongText(input) => {
                input.update(cx, |input, cx| input.set_invalid(invalid, cx));
            }
            Control::Number(input) => input.update(cx, |input, cx| input.set_invalid(invalid, cx)),
            Control::Choice(_) | Control::Checkbox(_) => {}
        }
    }

    fn set_disabled(&self, disabled: bool, cx: &mut App) {
        match &self.control {
            Control::Text(input) => input.update(cx, |input, cx| input.set_disabled(disabled, cx)),
            Control::LongText(input) => {
                input.update(cx, |input, cx| input.set_disabled(disabled, cx));
            }
            Control::Number(input) => {
                input.update(cx, |input, cx| input.set_disabled(disabled, cx));
            }
            Control::Choice(_) | Control::Checkbox(_) => {}
        }
    }
}

/// A whole form from a list of fields: it holds the values, checks them and shows what is
/// wrong.
///
/// The button, or Enter in a line of text, sends the form. The errors appear when the user
/// tries to send it, the focus goes to the first one, and each goes away as soon as the
/// value is right. For a form with its own layout, put the controls in
/// [`Field`](super::Field)s instead.
///
/// It holds state, so it is a view: create it once with `cx.new` and keep the [`Entity`].
///
/// ```
/// # use gpui::{App, AppContext, Entity};
/// # use ruxtui::{Form, FormEvent, FormField};
/// # fn example(cx: &mut App) -> Entity<Form> {
/// let form = cx.new(|cx| {
///     Form::new(
///         [
///             FormField::text("name", "Name").required(),
///             FormField::choice("team", "Team", ["Design", "Platform"]),
///             FormField::checkbox("terms", "Accept the terms").required(),
///         ],
///         cx,
///     )
/// });
/// cx.subscribe(&form, |_, event, _| {
///     if let FormEvent::Submit(values) = event {
///         println!("{} {:?}", values.text("name"), values.choice("team"));
///     }
/// })
/// .detach();
/// # form
/// # }
/// ```
pub struct Form {
    entries: Vec<Entry>,
    names: FormNames,
    hide_button: bool,
    disabled: bool,
    /// Whether the user tried to send it, and so sees the errors.
    tried: bool,
    /// Field to focus in the next frame.
    reach: Option<usize>,
}

impl EventEmitter<FormEvent> for Form {}

impl Form {
    /// Creates a form with these fields. Their keys must be different.
    pub fn new(fields: impl IntoIterator<Item = FormField>, cx: &mut Context<Self>) -> Self {
        let entries = fields
            .into_iter()
            .enumerate()
            .map(|(index, field)| Self::entry(index, field, cx))
            .collect();
        Self {
            entries,
            names: FormNames::default(),
            hide_button: false,
            disabled: false,
            tried: false,
            reach: None,
        }
    }

    fn entry(index: usize, field: FormField, cx: &mut Context<Self>) -> Entry {
        let label = field.label.clone();
        let placeholder = field.placeholder.clone();
        let on_text =
            move |event: &InputChange, form: &mut Self, cx: &mut Context<Self>| match event {
                InputChange::Change(_) => form.changed(index, cx),
                InputChange::Submit => form.submit(cx),
            };
        let (control, changes) = match (&field.kind, &field.value) {
            (Kind::Text, FormValue::Text(value)) => {
                let input = cx.new(|cx| {
                    Input::new(label, cx)
                        .placeholder(placeholder)
                        .default_value(value.clone())
                });
                let changes = cx.subscribe(&input, move |form, _, event, cx| {
                    on_text(event, form, cx);
                });
                (Control::Text(input), Some(changes))
            }
            (Kind::LongText, FormValue::Text(value)) => {
                let input = cx.new(|cx| {
                    Textarea::new(label, cx)
                        .placeholder(placeholder)
                        .default_value(value.clone())
                });
                let changes = cx.subscribe(&input, move |form, _, event, cx| {
                    on_text(event, form, cx);
                });
                (Control::LongText(input), Some(changes))
            }
            (Kind::Number { min, max, step }, FormValue::Number(value)) => {
                let input = cx.new(|cx| {
                    NumberInput::new(label, cx)
                        .range(*min, *max)
                        .step(*step)
                        .default_value(*value)
                });
                let changes = cx.subscribe(&input, move |form, _, event, cx| match event {
                    NumberInputChange::Change(_) => form.changed(index, cx),
                    NumberInputChange::Submit => form.submit(cx),
                });
                (Control::Number(input), Some(changes))
            }
            (_, FormValue::Choice(choice)) => (Control::Choice(*choice), None),
            (_, value) => (Control::Checkbox(!value.is_empty()), None),
        };
        Entry {
            field,
            control,
            holder: cx.focus_handle(),
            error: None,
            _changes: changes,
        }
    }

    /// Translates the texts of the interface.
    pub fn names(mut self, names: FormNames) -> Self {
        self.names = names;
        self
    }

    /// Leaves out the button, for a form that another button sends with
    /// [`submit`](Self::submit), such as one in the footer of a dialog.
    pub fn hide_button(mut self, hide_button: bool) -> Self {
        self.hide_button = hide_button;
        self
    }

    /// What the user filled in so far, right or not.
    pub fn values(&self, cx: &App) -> FormValues {
        FormValues(
            self.entries
                .iter()
                .map(|entry| (entry.field.key.clone(), entry.value(cx)))
                .collect(),
        )
    }

    /// Tries to send the form, as the button does.
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        self.tried = true;
        for entry in &mut self.entries {
            entry.error = None;
        }
        self.mark(cx);
        self.reach = self
            .entries
            .iter()
            .position(|entry| entry.problem(&self.names, cx).is_some());
        if self.reach.is_none() {
            cx.emit(FormEvent::Submit(self.values(cx)));
        }
        cx.notify();
    }

    /// Shows an error in a field, for example an answer of a server. It goes away when the
    /// user changes the field.
    pub fn set_error(&mut self, key: &str, error: impl Into<SharedString>, cx: &mut Context<Self>) {
        if let Some(index) = self.entries.iter().position(|entry| entry.field.key == key) {
            self.entries[index].error = Some(error.into());
            self.reach = Some(index);
            self.mark(cx);
            cx.notify();
        }
    }

    /// Enables or disables the whole form, for example while it is being sent.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        for entry in &self.entries {
            entry.set_disabled(disabled, cx);
        }
        cx.notify();
    }

    /// Goes back to the values that the fields started with, without errors.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.tried = false;
        for entry in &mut self.entries {
            entry.error = None;
            match (&mut entry.control, &entry.field.value) {
                (Control::Text(input), FormValue::Text(value)) => {
                    input.update(cx, |input, cx| input.set_value(value.clone(), cx));
                }
                (Control::LongText(input), FormValue::Text(value)) => {
                    input.update(cx, |input, cx| input.set_value(value.clone(), cx));
                }
                (Control::Number(input), FormValue::Number(value)) => {
                    input.update(cx, |input, cx| input.set_value(*value, cx));
                }
                (Control::Choice(choice), FormValue::Choice(value)) => *choice = *value,
                (Control::Checkbox(checked), value) => *checked = !value.is_empty(),
                _ => {}
            }
        }
        self.mark(cx);
        cx.notify();
    }

    fn error(&self, entry: &Entry, cx: &App) -> Option<SharedString> {
        let problem = || entry.problem(&self.names, cx).filter(|_| self.tried);
        entry.error.clone().or_else(problem)
    }

    /// Passes the errors on to the controls that show them.
    fn mark(&self, cx: &mut App) {
        for entry in &self.entries {
            let invalid = self.error(entry, cx).is_some();
            entry.set_invalid(invalid, cx);
        }
    }

    fn changed(&mut self, index: usize, cx: &mut Context<Self>) {
        let entry = &mut self.entries[index];
        entry.error = None;
        cx.emit(FormEvent::Change(entry.field.key.clone()));
        self.mark(cx);
        cx.notify();
    }

    fn row(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let entry = &self.entries[index];
        let error = self.error(entry, cx);
        let (label, disabled) = (entry.field.label.clone(), self.disabled);
        let id = ElementId::from(("field", index));
        let holder = div()
            .debug_selector(move || format!("ruxtui-form-field-{index}"))
            .track_focus(&entry.holder);

        if let Control::Checkbox(checked) = entry.control {
            let colors = &cx.theme().colors;
            let message = match (error, &entry.field.description) {
                (Some(error), _) => Some(
                    div()
                        .id("error")
                        .role(Role::Alert)
                        .aria_label(error.clone())
                        .text_color(colors.destructive)
                        .child(error),
                ),
                (None, description) => description.clone().map(|description| {
                    div()
                        .id("description")
                        .text_color(colors.muted_foreground)
                        .child(description)
                }),
            };
            return holder
                .flex()
                .flex_col()
                .gap(space::XS)
                .child(
                    Checkbox::new(id, label)
                        .checked(checked)
                        .disabled(disabled)
                        .on_change(cx.listener(move |form, checked: &bool, _, cx| {
                            form.entries[index].control = Control::Checkbox(*checked);
                            form.changed(index, cx);
                        })),
                )
                // In line with the text of the checkbox.
                .children(message.map(|message| message.pl(rems(1.5)).text_token(text::BASE)));
        }

        let mut field = Field::new(id, label.clone())
            .error(error)
            .disabled(disabled);
        if let Some(description) = &entry.field.description {
            field = field.description(description.clone());
        }
        holder.child(match &entry.control {
            Control::Text(input) => field.target(input.focus_handle(cx)).child(input.clone()),
            Control::LongText(input) => field.target(input.focus_handle(cx)).child(input.clone()),
            Control::Number(input) => field.target(input.focus_handle(cx)).child(input.clone()),
            Control::Choice(choice) => {
                let options = match &entry.field.kind {
                    Kind::Choice(options) => options.clone(),
                    _ => Vec::new(),
                };
                let mut select = Select::new("select", label)
                    .options(options)
                    .selected(*choice)
                    .disabled(disabled)
                    .on_change(cx.listener(move |form, choice: &usize, _, cx| {
                        form.entries[index].control = Control::Choice(Some(*choice));
                        form.changed(index, cx);
                    }));
                if !entry.field.placeholder.is_empty() {
                    select = select.placeholder(entry.field.placeholder.clone());
                }
                field.child(select)
            }
            Control::Checkbox(_) => field,
        })
    }
}

impl Render for Form {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(index) = self.reach.take() {
            let holder = self.entries[index].holder.clone();
            window.defer(cx, move |window, cx| {
                window.focus(&holder, cx);
                focus::step_within(&holder, Window::focus_next, window, cx);
            });
        }
        let rows: Vec<_> = (0..self.entries.len())
            .map(|index| self.row(index, cx).into_any_element())
            .collect();
        div()
            .id(("ruxtui-form", cx.entity_id()))
            .role(Role::Form)
            .flex()
            .flex_col()
            .gap(space::LG)
            .w_full()
            .children(rows)
            .when(!self.hide_button, |this| {
                this.child(
                    div().flex().child(
                        Button::new("submit", self.names.submit.clone())
                            .disabled(self.disabled)
                            .on_click(cx.listener(|form, _, _, cx| form.submit(cx))),
                    ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::components::testing::{click, draw, press};

    type Events = Rc<RefCell<Vec<FormEvent>>>;

    fn fields() -> [FormField; 5] {
        [
            FormField::text("email", "Email").required().check(|value| {
                let FormValue::Text(email) = value else {
                    return None;
                };
                (!email.contains('@')).then(|| "Add an @".into())
            }),
            FormField::long_text("notes", "Notes").description("If any."),
            FormField::number("seats", "Seats")
                .range(1., 9., 1.)
                .value(FormValue::Number(2.)),
            FormField::choice("team", "Team", ["Design", "Platform"])
                .placeholder("Pick a team")
                .required(),
            FormField::checkbox("terms", "Accept the terms").required(),
        ]
    }

    fn open(cx: &mut TestAppContext) -> (Entity<Form>, Events, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let form = cx.new(|cx| Form::new(fields(), cx));
        let events = Events::default();
        let heard = events.clone();
        cx.update(|cx| {
            cx.subscribe(&form, move |_, event: &FormEvent, _| {
                heard.borrow_mut().push(event.clone());
            })
            .detach();
        });
        let shown = form.clone();
        let cx = draw(cx, move || div().w(px(300.)).child(shown.clone()));
        (form, events, cx)
    }

    fn errors(form: &Entity<Form>, cx: &mut VisualTestContext) -> Vec<Option<String>> {
        form.read_with(cx, |form, cx| {
            form.entries
                .iter()
                .map(|entry| form.error(entry, cx).map(|error| error.to_string()))
                .collect()
        })
    }

    fn sent(events: &Events) -> Option<FormValues> {
        events.borrow_mut().drain(..).find_map(|event| match event {
            FormEvent::Submit(values) => Some(values),
            FormEvent::Change(_) => None,
        })
    }

    #[gpui::test]
    fn sends_what_the_user_filled_in(cx: &mut TestAppContext) {
        let (form, events, cx) = open(cx);
        press(cx, "tab");
        cx.simulate_input("ana@acme.com");
        press(cx, "tab");
        cx.simulate_input("Hello");
        press(cx, "tab up tab");
        // The list opens on the first option.
        press(cx, "enter");
        cx.run_until_parked();
        press(cx, "down enter tab space");
        assert_eq!(errors(&form, cx), [None, None, None, None, None]);
        press(cx, "tab enter");
        let values = sent(&events).expect("sent");
        assert_eq!(values.text("email"), "ana@acme.com");
        assert_eq!(values.text("notes"), "Hello");
        assert_eq!(values.number("seats"), Some(3.));
        assert_eq!(values.choice("team"), Some(1));
        assert!(values.is_checked("terms"));
        assert_eq!(values.iter().count(), 5);
        // Of another kind, or that does not exist.
        assert_eq!(values.number("email"), None);
        assert_eq!(values.choice("email"), None);
        assert_eq!(values.text("other"), "");
    }

    #[gpui::test]
    fn shows_the_errors_only_after_trying_to_send(cx: &mut TestAppContext) {
        let (form, events, cx) = open(cx);
        press(cx, "tab");
        cx.simulate_input("ana");
        assert_eq!(errors(&form, cx), [None, None, None, None, None]);
        press(cx, "enter");
        let required = || Some("This field is required".to_owned());
        assert_eq!(
            errors(&form, cx),
            [Some("Add an @".into()), None, None, required(), required()]
        );
        assert!(sent(&events).is_none());
        cx.simulate_input("@acme.com");
        assert_eq!(errors(&form, cx)[0], None);
    }

    #[gpui::test]
    fn focus_goes_to_the_first_error(cx: &mut TestAppContext) {
        let (form, events, cx) = open(cx);
        cx.update(|_, cx| form.update(cx, Form::submit));
        cx.run_until_parked();
        cx.simulate_input("ana@acme.com");
        press(cx, "enter");
        // The select has no value, and takes the focus. Space opens it.
        press(cx, "space");
        cx.run_until_parked();
        press(cx, "enter enter");
        press(cx, "tab space tab enter");
        assert_eq!(sent(&events).expect("sent").choice("team"), Some(0));
    }

    #[gpui::test]
    fn an_error_of_the_caller_lasts_until_a_change(cx: &mut TestAppContext) {
        let (form, _, cx) = open(cx);
        cx.update(|_, cx| {
            form.update(cx, |form, cx| {
                form.set_error("email", "Already in use", cx);
                form.set_error("other", "Nobody sees this", cx);
            });
        });
        cx.run_until_parked();
        assert_eq!(errors(&form, cx)[0].as_deref(), Some("Already in use"));
        cx.simulate_input("a");
        assert_eq!(errors(&form, cx)[0], None);
    }

    #[gpui::test]
    fn reset_goes_back_to_the_start(cx: &mut TestAppContext) {
        let (form, _, cx) = open(cx);
        let start = form.read_with(cx, |form, cx| form.values(cx));
        press(cx, "tab x tab y tab up tab tab space");
        cx.update(|_, cx| form.update(cx, Form::submit));
        assert_ne!(form.read_with(cx, |form, cx| form.values(cx)), start);
        cx.update(|_, cx| form.update(cx, Form::reset));
        assert_eq!(form.read_with(cx, |form, cx| form.values(cx)), start);
        assert_eq!(errors(&form, cx), [None, None, None, None, None]);
    }

    #[gpui::test]
    fn a_disabled_form_takes_nothing(cx: &mut TestAppContext) {
        let (form, events, cx) = open(cx);
        cx.update(|_, cx| form.update(cx, |form, cx| form.set_disabled(true, cx)));
        cx.run_until_parked();
        click(cx, "ruxtui-form-field-4");
        press(cx, "tab x enter");
        cx.update(|_, cx| form.update(cx, Form::submit));
        assert!(events.borrow().is_empty());
    }

    #[test]
    fn a_field_ignores_a_value_of_another_kind() {
        let field = FormField::text("name", "Name")
            .value(FormValue::Number(3.))
            .range(0., 1., 1.);
        assert_eq!(field.value, FormValue::Text(SharedString::default()));
        assert_eq!(field.kind, Kind::Text);
    }
}
