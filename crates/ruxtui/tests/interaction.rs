//! Drives the components through a real window tree: clicks, keys and focus.

use gpui::{
    Context, Entity, IntoElement, KeyUpEvent, Keystroke, Modifiers, ParentElement, Render,
    Subscription, TestAppContext, VisualTestContext, Window, div, prelude::*,
};
use ruxtui::{Button, Checkbox, Input, InputChange, app_root};

const PASTE: &str = if cfg!(target_os = "macos") {
    "cmd-v"
} else {
    "ctrl-v"
};
const SELECT_ALL_AND_CUT: &str = if cfg!(target_os = "macos") {
    "cmd-a cmd-x"
} else {
    "ctrl-a ctrl-x"
};

struct Form {
    input: Entity<Input>,
    events: Vec<InputChange>,
    clicks: usize,
    checked: bool,
    disabled: bool,
    loading: bool,
    _subscription: Subscription,
}

impl Form {
    fn new(cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| Input::new("Name", cx));
        let subscription = cx.subscribe(&input, |this: &mut Self, _, event: &InputChange, _| {
            this.events.push(event.clone());
        });
        Self {
            input,
            events: Vec::new(),
            clicks: 0,
            checked: false,
            disabled: false,
            loading: false,
            _subscription: subscription,
        }
    }
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app_root(cx)
            .child(
                div()
                    .debug_selector(|| "input".into())
                    .child(self.input.clone()),
            )
            .child(
                div().flex().child(
                    div().debug_selector(|| "checkbox".into()).child(
                        Checkbox::new("checkbox", "Accept")
                            .checked(self.checked)
                            .disabled(self.disabled)
                            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                this.checked = *checked;
                                cx.notify();
                            })),
                    ),
                ),
            )
            .child(
                div().flex().child(
                    div().debug_selector(|| "button".into()).child(
                        Button::new("button", "Save")
                            .disabled(self.disabled)
                            .loading(self.loading)
                            .on_click(cx.listener(|this, _, _, _| this.clicks += 1)),
                    ),
                ),
            )
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<Form>, &mut VisualTestContext) {
    cx.update(|cx| ruxtui::init(cx).unwrap());
    let (form, cx) = cx.add_window_view(|_, cx| Form::new(cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (form, cx)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).expect("element was painted");
    cx.simulate_click(bounds.center(), Modifiers::default());
}

/// Presses and releases a key. Controls activate on release, which
/// `simulate_keystrokes` does not send.
fn press(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_keystrokes(key);
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse(key).unwrap(),
    });
}

fn value(form: &Entity<Form>, cx: &mut VisualTestContext) -> String {
    form.read_with(cx, |form, cx| form.input.read(cx).value().to_string())
}

#[gpui::test]
fn button_responds_to_click_and_keyboard(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    click(cx, "button");
    press(cx, "enter");
    press(cx, "space");
    assert_eq!(form.read_with(cx, |form, _| form.clicks), 3);
}

#[gpui::test]
fn loading_button_keeps_focus_but_ignores_clicks(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    click(cx, "button");
    form.update(cx, |form, cx| {
        form.loading = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.focused(cx).is_some()));
    click(cx, "button");
    press(cx, "enter");
    assert_eq!(form.read_with(cx, |form, _| form.clicks), 1);

    form.update(cx, |form, cx| {
        form.loading = false;
        cx.notify();
    });
    cx.run_until_parked();
    press(cx, "enter");
    assert_eq!(form.read_with(cx, |form, _| form.clicks), 2);
}

#[gpui::test]
fn checkbox_toggles_by_click_and_keyboard(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    click(cx, "checkbox");
    assert!(form.read_with(cx, |form, _| form.checked));
    press(cx, "space");
    assert!(!form.read_with(cx, |form, _| form.checked));
}

#[gpui::test]
fn disabled_controls_ignore_clicks(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    form.update(cx, |form, cx| {
        form.disabled = true;
        form.input
            .update(cx, |input, cx| input.set_disabled(true, cx));
        cx.notify();
    });
    cx.run_until_parked();
    for selector in ["button", "checkbox", "input"] {
        click(cx, selector);
    }
    cx.simulate_input("x");
    assert_eq!(value(&form, cx), "");
    form.read_with(cx, |form, _| {
        assert_eq!(form.clicks, 0);
        assert!(!form.checked);
    });
}

#[gpui::test]
fn tab_walks_through_controls(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    cx.simulate_keystrokes("tab");
    cx.simulate_input("a");
    assert_eq!(value(&form, cx), "a");
    for key in ["tab", "space", "tab", "space"] {
        press(cx, key);
    }
    form.read_with(cx, |form, _| {
        assert!(form.checked);
        assert_eq!(form.clicks, 1);
    });
    press(cx, "shift-tab");
    press(cx, "space");
    assert!(!form.read_with(cx, |form, _| form.checked));
}

#[gpui::test]
fn input_edits_text(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    click(cx, "input");
    cx.simulate_input("hello world");
    cx.simulate_keystrokes("shift-home backspace");
    assert_eq!(value(&form, cx), "");

    cx.simulate_input("ação");
    cx.simulate_keystrokes("left backspace");
    assert_eq!(value(&form, cx), "aço");
    cx.simulate_keystrokes("home delete end");
    cx.simulate_input("!");
    assert_eq!(value(&form, cx), "ço!");
}

#[gpui::test]
fn input_uses_the_clipboard_on_a_single_line(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    click(cx, "input");
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("a\r\nb\nc".into()));
    cx.simulate_keystrokes(PASTE);
    assert_eq!(value(&form, cx), "a b c");
    cx.simulate_keystrokes(SELECT_ALL_AND_CUT);
    assert_eq!(value(&form, cx), "");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("a b c"));
}

#[gpui::test]
fn input_emits_only_user_changes(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    form.update(cx, |form, cx| {
        form.input.update(cx, |input, cx| input.set_value("a", cx));
    });
    click(cx, "input");
    cx.simulate_keystrokes("end");
    cx.simulate_input("b");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        form.read_with(cx, |form, _| form.events.clone()),
        [InputChange::Change("ab".into()), InputChange::Submit]
    );
}
