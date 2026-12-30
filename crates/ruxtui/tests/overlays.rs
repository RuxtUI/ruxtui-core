//! Label, Switch, Select, Tooltip and Dialog, driven by mouse and keyboard.

use std::time::Duration;

use gpui::{
    Context, Entity, Focusable, IntoElement, KeyUpEvent, Keystroke, Modifiers, ParentElement,
    Render, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use ruxtui::{Button, Dialog, Input, Label, Select, Separator, Switch, Theme, Tooltip, app_root};

const OPTIONS: [&str; 4] = ["Apple", "Banana", "Blueberry", "Cherry"];

struct Form {
    input: Entity<Input>,
    disabled: bool,
    on: bool,
    selected: Option<usize>,
    choices: usize,
    dialog: bool,
    dialog_has_controls: bool,
    dialog_selected: Option<usize>,
}

impl Form {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            input: cx.new(|cx| Input::new("Name", cx)),
            disabled: false,
            on: false,
            selected: None,
            choices: 0,
            dialog: false,
            dialog_has_controls: true,
            dialog_selected: None,
        }
    }

    fn dialog(&self, cx: &mut Context<Self>) -> Dialog {
        let form = cx.weak_entity();
        let dialog = Dialog::new("dialog", "Settings")
            .open(self.dialog)
            .on_close(move |_, cx| {
                form.update(cx, |form, cx| {
                    form.dialog = false;
                    cx.notify();
                })
                .unwrap();
            });
        if !self.dialog_has_controls {
            return dialog;
        }
        dialog
            .description("Description")
            .child(
                Select::new("inner", "Inner")
                    .options(OPTIONS)
                    .selected(self.dialog_selected)
                    .on_change(cx.listener(|form, index: &usize, _, cx| {
                        form.dialog_selected = Some(*index);
                        cx.notify();
                    })),
            )
            .action(Button::new("done", "Done"))
    }
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let part = |name: &'static str| div().flex().debug_selector(move || name.into());
        app_root(cx)
            .flex()
            .flex_col()
            .items_start()
            .p(px(80.))
            .child(
                part("label").child(
                    Label::new("Name")
                        .target(self.input.focus_handle(cx))
                        .disabled(self.disabled),
                ),
            )
            .child(self.input.clone())
            .child(
                part("switch").child(
                    Switch::new("switch", "Wi-Fi")
                        .checked(self.on)
                        .disabled(self.disabled)
                        .on_change(cx.listener(|form, on: &bool, _, cx| {
                            form.on = *on;
                            cx.notify();
                        })),
                ),
            )
            .child(
                part("select").w(px(200.)).child(
                    Select::new("select", "Fruit")
                        .placeholder("Choose")
                        .options(OPTIONS)
                        .selected(self.selected)
                        .disabled(self.disabled)
                        .on_change(cx.listener(|form, index: &usize, _, cx| {
                            form.selected = Some(*index);
                            form.choices += 1;
                            cx.notify();
                        })),
                ),
            )
            .child(
                part("tooltip").child(Tooltip::new("tip", "Opens the settings").child(
                    Button::new("open", "Open").on_click(cx.listener(|form, _, _, cx| {
                        form.dialog = true;
                        cx.notify();
                    })),
                )),
            )
            .child(self.dialog(cx))
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<Form>, &mut VisualTestContext) {
    cx.update(|cx| ruxtui::init(cx).unwrap());
    let (form, cx) = cx.add_window_view(|_, cx| Form::new(cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (form, cx)
}

/// Lets time pass and draws the next frame, which tests do not do on their own.
fn wait(cx: &mut VisualTestContext, milliseconds: u64) {
    cx.run_until_parked();
    cx.executor()
        .advance_clock(Duration::from_millis(milliseconds));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

/// Whether it is on screen once the animations end.
fn is_shown(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    wait(cx, 200);
    cx.debug_bounds(selector).is_some()
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    cx.run_until_parked();
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn press(cx: &mut VisualTestContext, keys: &'static str) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(key).unwrap(),
        });
    }
}

fn hover(cx: &mut VisualTestContext, selector: &'static str) {
    let center = cx.debug_bounds(selector).expect(selector).center();
    cx.simulate_mouse_move(center, None, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn label_click_focuses_its_control(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    click(cx, "label");
    cx.simulate_input("a");
    let value = form.read_with(cx, |form, cx| form.input.read(cx).value().clone());
    assert_eq!(value, "a");
}

#[gpui::test]
fn disabled_controls_do_not_respond(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    form.update(cx, |form, cx| {
        form.disabled = true;
        cx.notify();
    });
    for part in ["label", "switch", "select"] {
        click(cx, part);
    }
    cx.simulate_input("a");
    assert!(!is_shown(cx, "ruxtui-select-list"));
    form.read_with(cx, |form, cx| {
        assert!(!form.on);
        assert_eq!(form.input.read(cx).value(), "");
    });
}

#[gpui::test]
fn switch_flips_by_click_and_keyboard(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    click(cx, "switch");
    assert!(form.read_with(cx, |form, _| form.on));
    press(cx, "space");
    assert!(!form.read_with(cx, |form, _| form.on));
}

#[gpui::test]
fn select_opens_chooses_and_closes_with_the_mouse(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    click(cx, "select");
    assert!(is_shown(cx, "ruxtui-select-list"));
    hover(cx, "ruxtui-option-1");
    click(cx, "ruxtui-option-2");
    assert!(!is_shown(cx, "ruxtui-select-list"));
    assert_eq!(form.read_with(cx, |form, _| form.selected), Some(2));

    click(cx, "select");
    click(cx, "select");
    assert!(!is_shown(cx, "ruxtui-select-list"), "the field toggles");

    click(cx, "select");
    cx.simulate_click(point(px(700.), px(500.)), Modifiers::default());
    assert!(!is_shown(cx, "ruxtui-select-list"), "a click outside");
    assert_eq!(form.read_with(cx, |form, _| form.choices), 1);
}

#[gpui::test]
fn select_works_with_the_keyboard(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    press(cx, "tab tab tab");
    let selected = |cx: &mut VisualTestContext| form.read_with(cx, |form, _| form.selected);
    for (keys, expected) in [
        ("enter enter", 0),
        ("space end space", 3),
        ("down home enter", 0),
        ("up down down down down down up enter", 2),
        // The letter goes to the next match, then wraps around.
        ("enter b enter", 1),
        ("enter b enter", 2),
        ("enter z c enter", 3),
    ] {
        press(cx, keys);
        assert_eq!(selected(cx), Some(expected), "{keys}");
        assert!(!is_shown(cx, "ruxtui-select-list"), "{keys}");
    }

    let choices = form.read_with(cx, |form, _| form.choices);
    press(cx, "enter enter");
    assert_eq!(
        form.read_with(cx, |form, _| form.choices),
        choices,
        "choosing the same option is not a change"
    );
    for close in ["escape", "tab"] {
        press(cx, "down");
        assert!(is_shown(cx, "ruxtui-select-list"));
        press(cx, close);
        assert!(!is_shown(cx, "ruxtui-select-list"), "{close}");
    }
    assert!(
        is_shown(cx, "ruxtui-tooltip"),
        "Tab went to the next control"
    );
    press(cx, "shift-tab");
    assert!(!is_shown(cx, "ruxtui-select-list"), "it stays closed");
    press(cx, "down shift-tab space");
    assert!(
        form.read_with(cx, |form, _| form.on),
        "Shift+Tab went to the switch before it"
    );
}

#[gpui::test]
fn tooltip_follows_hover_and_hides_on_press(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    assert!(!is_shown(cx, "ruxtui-tooltip"));
    hover(cx, "tooltip");
    hover(cx, "ruxtui-tooltip-trigger");
    assert!(is_shown(cx, "ruxtui-tooltip"));
    let tip = cx.debug_bounds("ruxtui-tooltip").unwrap();
    let trigger = cx.debug_bounds("ruxtui-tooltip-trigger").unwrap();
    assert!(tip.bottom() < trigger.top());
    assert_eq!(tip.center().x.round(), trigger.center().x.round());

    hover(cx, "label");
    assert!(!is_shown(cx, "ruxtui-tooltip"));
    hover(cx, "ruxtui-tooltip-trigger");
    click(cx, "ruxtui-tooltip-trigger");
    assert!(!is_shown(cx, "ruxtui-tooltip"));
}

#[gpui::test]
fn tooltip_shows_on_keyboard_focus_until_escape(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    press(cx, "tab tab tab tab");
    assert!(is_shown(cx, "ruxtui-tooltip"));
    press(cx, "escape");
    assert!(!is_shown(cx, "ruxtui-tooltip"));
    press(cx, "tab");
    assert!(!is_shown(cx, "ruxtui-tooltip"));
    press(cx, "shift-tab");
    assert!(is_shown(cx, "ruxtui-tooltip"));
}

#[gpui::test]
fn tooltip_moves_below_near_the_top_edge(cx: &mut TestAppContext) {
    struct Top;
    impl Render for Top {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            app_root(cx).child(
                div()
                    .flex()
                    .child(Tooltip::new("tip", "Hint").child(Button::new("a", "A"))),
            )
        }
    }
    cx.update(|cx| ruxtui::init(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Top);
    hover(cx, "ruxtui-tooltip-trigger");
    let tip = cx.debug_bounds("ruxtui-tooltip").unwrap();
    let trigger = cx.debug_bounds("ruxtui-tooltip-trigger").unwrap();
    assert!(tip.top() > trigger.bottom());
    assert!(tip.left() >= px(0.));
}

fn open_dialog(cx: &mut VisualTestContext) {
    press(cx, "tab tab tab tab enter");
    assert!(is_shown(cx, "ruxtui-dialog"));
}

#[gpui::test]
fn dialog_keeps_focus_inside_and_gives_it_back(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    open_dialog(cx);

    press(cx, "down down enter");
    let inner = |cx: &mut VisualTestContext| form.read_with(cx, |form, _| form.dialog_selected);
    assert_eq!(inner(cx), Some(1), "focus starts on the first control");
    let around = "tab tab tab";
    press(cx, around);
    press(cx, "down home enter");
    assert_eq!(inner(cx), Some(0), "Tab goes around inside the dialog");
    press(cx, "shift-tab shift-tab shift-tab");
    press(cx, "down end enter");
    assert_eq!(inner(cx), Some(3), "and backwards");

    press(cx, "down escape");
    assert!(
        is_shown(cx, "ruxtui-dialog"),
        "Escape closes the list first"
    );
    press(cx, "escape");
    assert!(!is_shown(cx, "ruxtui-dialog"));
    press(cx, "enter");
    assert!(is_shown(cx, "ruxtui-dialog"), "focus is back on the button");
}

#[gpui::test]
fn dialog_closes_with_the_mouse_and_blocks_the_page(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    for target in ["ruxtui-dialog-close", "select"] {
        form.update(cx, |form, cx| {
            form.dialog = true;
            cx.notify();
        });
        click(cx, "ruxtui-dialog");
        assert!(is_shown(cx, "ruxtui-dialog"), "a click inside keeps it");
        press(cx, "escape");
        form.update(cx, |form, cx| {
            form.dialog = true;
            cx.notify();
        });
        click(cx, target);
        assert!(!is_shown(cx, "ruxtui-dialog"), "{target}");
        assert!(!is_shown(cx, "ruxtui-select-list"));
    }
}

#[gpui::test]
fn dialog_without_controls_starts_on_its_close_button(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    form.update(cx, |form, _| form.dialog_has_controls = false);
    open_dialog(cx);
    press(cx, "enter");
    assert!(!is_shown(cx, "ruxtui-dialog"));
}

#[gpui::test]
fn dialog_fades_out_without_getting_in_the_way(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    open_dialog(cx);
    press(cx, "escape");
    wait(cx, 20);
    assert!(cx.debug_bounds("ruxtui-dialog").is_some(), "still leaving");
    press(cx, "escape");
    press(cx, "enter");
    assert!(
        form.read_with(cx, |form, _| form.dialog),
        "focus is already back on the button"
    );

    press(cx, "escape");
    wait(cx, 20);
    assert!(cx.debug_bounds("ruxtui-dialog").is_some());
    click(cx, "switch");
    assert!(form.read_with(cx, |form, _| form.on), "the page is free");
    assert!(!is_shown(cx, "ruxtui-dialog"));
}

#[gpui::test]
fn dialog_tells_screen_readers_its_description(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    cx.simulate_accessibility_activation();
    open_dialog(cx);
    let tree = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap();
    assert!(tree.contains(r#""description": "Description""#));
}

#[gpui::test]
fn dialog_closes_at_once_with_reduced_motion(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    open_dialog(cx);
    press(cx, "escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("ruxtui-dialog").is_none());
}

#[gpui::test]
fn dialog_opened_without_focus_leaves_none_behind(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    form.update(cx, |form, cx| {
        form.dialog = true;
        cx.notify();
    });
    assert!(is_shown(cx, "ruxtui-dialog"));
    assert!(cx.update(|window, cx| window.focused(cx)).is_some());
    press(cx, "escape");
    assert!(cx.update(|window, cx| window.focused(cx)).is_none());
}

#[gpui::test]
fn separators_fill_their_container(cx: &mut TestAppContext) {
    struct Lines;
    impl Render for Lines {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let part = |name: &'static str| div().debug_selector(move || name.into());
            app_root(cx).child(
                div()
                    .w(px(100.))
                    .child(part("horizontal").child(Separator::horizontal()))
                    .child(
                        div()
                            .flex()
                            .h(px(20.))
                            .child(part("vertical").flex().child(Separator::vertical())),
                    ),
            )
        }
    }
    cx.update(|cx| ruxtui::init(cx).unwrap());
    let (_, cx) = cx.add_window_view(|_, _| Lines);
    let size = |cx: &mut VisualTestContext, name| cx.debug_bounds(name).unwrap().size;
    assert_eq!(size(cx, "horizontal"), gpui::size(px(100.), px(1.)));
    assert_eq!(size(cx, "vertical"), gpui::size(px(1.), px(20.)));
}

#[gpui::test]
fn everything_paints_in_both_themes(cx: &mut TestAppContext) {
    let (form, cx) = open(cx);
    for theme in [Theme::light(), Theme::dark()] {
        cx.update(|_, cx| theme.apply(cx));
        for state in [false, true] {
            form.update(cx, |form, cx| {
                form.on = state;
                form.disabled = state;
                form.selected = state.then_some(0);
                cx.notify();
            });
            press(cx, "tab tab tab tab tab");
        }
        form.update(cx, |form, cx| {
            form.disabled = false;
            cx.notify();
        });
        click(cx, "select");
        assert!(is_shown(cx, "ruxtui-select-list"));
        press(cx, "escape");
    }
}
