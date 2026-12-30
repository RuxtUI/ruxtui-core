use std::rc::Rc;

use gpui::{
    Action, App, ClickEvent, ElementId, FocusHandle, IntoElement, Keystroke, KeystrokeEvent,
    ParentElement, RenderOnce, Role, SharedString, Styled, Subscription, WeakEntity, Window, div,
    prelude::*, rems,
};

use super::{
    Button, ButtonVariant, IconName, Kbd, LiveRegion, focus, kbd, picker_field::PickerField,
};
use crate::{
    ActiveTheme, FocusNext, FocusPrevious,
    tokens::{ControlSize, space},
};

/// Side of the clear button, small enough to fit inside every size of the field.
const CLEAR: f32 = 1.5;

const WAITING: &str = "Press a shortcut";
const RECORDING: &str = "Recording. Press a shortcut, or Escape to cancel.";

type ChangeHandler = Rc<dyn Fn(&Option<SharedString>, &mut Window, &mut App)>;

#[derive(Default)]
struct State {
    /// The interceptor of the keys, while the field records.
    recording: Option<Subscription>,
    /// The last recording gave a shortcut, which screen readers have to hear.
    recorded: bool,
}

impl State {
    fn stop(&mut self) {
        self.recording = None;
        self.recorded = false;
    }
}

/// Field that records a keyboard shortcut, for the settings of an application.
///
/// It is controlled: the caller keeps the shortcut and updates it in
/// [`on_change`](Self::on_change). The shortcut is text written like a GPUI key
/// binding, such as `ctrl-shift-p`, so it can be saved as it is, shown with
/// [`Kbd::shortcut`] and bound with `KeyBinding::load`. It only records: the
/// application binds the action.
///
/// Enter, Space or a click start recording. The first combination that counts as a
/// shortcut ends it: a function key, or any other key pressed with Ctrl, Alt or the
/// Command, Windows or Super key. Shift alone does not count, because it only writes
/// capitals and symbols. Escape cancels, as does leaving the field. Tab and Shift Tab
/// cancel and move on. While it records, the key bindings of the application do not run.
///
/// ```
/// # use ruxtui::ShortcutInput;
/// ShortcutInput::new("search-shortcut", "Open search")
///     .shortcut(Some("ctrl-k"))
///     .on_change(|shortcut, _window, _cx| println!("{shortcut:?}"));
/// ```
#[derive(IntoElement)]
pub struct ShortcutInput {
    id: ElementId,
    label: SharedString,
    placeholder: SharedString,
    shortcut: Option<SharedString>,
    size: ControlSize,
    disabled: bool,
    invalid: bool,
    on_change: Option<ChangeHandler>,
}

impl ShortcutInput {
    /// Creates a field without a shortcut. Screen readers announce `label`. The `id`
    /// must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            placeholder: "Not set".into(),
            shortcut: None,
            size: ControlSize::default(),
            disabled: false,
            invalid: false,
            on_change: None,
        }
    }

    /// Text shown while there is no shortcut. The default is "Not set".
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets the current shortcut, written like a GPUI key binding.
    pub fn shortcut(mut self, shortcut: Option<impl Into<SharedString>>) -> Self {
        self.shortcut = shortcut.map(Into::into);
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// When disabled, it takes neither focus nor clicks, and cannot be cleared.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the shortcut as invalid, for example one that another command uses.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Called with the shortcut the user recorded, or `None` when they cleared it.
    pub fn on_change(
        mut self,
        handler: impl Fn(&Option<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('f')
        .is_some_and(|number| number.parse::<u8>().is_ok())
}

/// Whether the keys can be bound without taking over typing.
fn is_shortcut(keystroke: &Keystroke) -> bool {
    let modifiers = keystroke.modifiers;
    !keystroke.is_modifier_key()
        && (is_function_key(&keystroke.key)
            || modifiers.control
            || modifiers.alt
            || modifiers.platform)
}

/// What the interceptor needs while the field records.
#[derive(Clone)]
struct Recorder {
    /// Weak, because the state owns the interceptor that holds this.
    state: WeakEntity<State>,
    focus: FocusHandle,
    shortcut: Option<SharedString>,
    on_change: Option<ChangeHandler>,
}

impl Recorder {
    fn start(&self, window: &mut Window, cx: &mut App) {
        let own_window = window.window_handle();
        let recorder = self.clone();
        // Interceptors run before the key bindings, so the recorded keys trigger nothing.
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() == own_window && recorder.focus.is_focused(window) {
                cx.stop_propagation();
                recorder.press(event, window, cx);
            }
        });
        self.update(cx, |state| {
            state.recording = Some(keys);
            state.recorded = false;
        });
    }

    fn press(&self, event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        match keystroke.key.as_str() {
            "escape" if !modifiers.modified() => self.stop(false, cx),
            // Sent from here so that no other binding of Tab runs.
            "tab" if !(modifiers.control || modifiers.alt || modifiers.platform) => {
                self.stop(false, cx);
                let action: Box<dyn Action> = if modifiers.shift {
                    Box::new(FocusPrevious)
                } else {
                    Box::new(FocusNext)
                };
                window.dispatch_action(action, cx);
            }
            _ if is_shortcut(keystroke) => {
                self.stop(true, cx);
                let os = cx.platform_info().os;
                self.change(Some(keystroke.unparse(os).into()), window, cx);
            }
            _ => {}
        }
    }

    fn stop(&self, recorded: bool, cx: &mut App) {
        self.update(cx, |state| {
            state.stop();
            state.recorded = recorded;
        });
    }

    fn update(&self, cx: &mut App, change: impl FnOnce(&mut State)) {
        // Fails only if the field has left the tree.
        let _ = self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    fn change(&self, shortcut: Option<SharedString>, window: &mut Window, cx: &mut App) {
        if let Some(on_change) = &self.on_change
            && self.shortcut != shortcut
        {
            on_change(&shortcut, window, cx);
        }
    }
}

impl RenderOnce for ShortcutInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let state =
            window.use_keyed_state((self.id.clone(), "recording"), cx, |_, _| State::default());
        if self.disabled || !focus.is_focused(window) {
            state.update(cx, |state, _| state.stop());
        }
        let recording = state.read(cx).recording.is_some();
        let recorded = state.read(cx).recorded;

        let os = cx.platform_info().os;
        let spoken = self
            .shortcut
            .as_ref()
            .map(|shortcut| kbd::text(shortcut, os));
        let status = match &spoken {
            _ if recording => RECORDING.into(),
            Some(spoken) if recorded => spoken.clone(),
            _ => SharedString::default(),
        };
        let content = if recording {
            Some(
                div()
                    .text_color(cx.theme().colors.muted_foreground)
                    .child(WAITING)
                    .into_any_element(),
            )
        } else {
            self.shortcut
                .clone()
                .map(|shortcut| Kbd::shortcut(shortcut).into_any_element())
        };
        let clearable = self.shortcut.is_some() && !self.disabled;

        let recorder = Recorder {
            state: state.downgrade(),
            focus: focus.clone(),
            shortcut: self.shortcut,
            on_change: self.on_change,
        };

        let field = PickerField {
            id: &self.id,
            label: self.label.clone(),
            placeholder: self.placeholder,
            value: spoken,
            icon: None,
            size: self.size,
            open: None,
            waiting: recording,
            content,
            place: None,
            disabled: self.disabled,
            invalid: self.invalid,
        }
        .draw(&focus, window, cx)
        .role(Role::Button)
        .debug_selector(|| "ruxtui-shortcut-input".into())
        .when(!self.disabled, |this| {
            let start = recorder.clone();
            let leave = recorder.clone();
            // Enter and Space click too, on release.
            this.on_click(move |_: &ClickEvent, window, cx| start.start(window, cx))
                .on_mouse_down_out(move |_, _, cx| leave.stop(false, cx))
        })
        .when(clearable, |this| {
            this.child(div().flex_none().w(rems(CLEAR)))
        });

        let clear = clearable.then(|| {
            let id = (self.id.clone(), "clear");
            let name = format!("Clear shortcut for {}", self.label);
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right(space::XS)
                .flex()
                .items_center()
                .child(
                    div()
                        .debug_selector(|| "ruxtui-shortcut-clear".into())
                        // Or the field under the button would be clicked too.
                        .occlude()
                        .child(
                            Button::icon_only(id, name, IconName::X)
                                .variant(ButtonVariant::Ghost)
                                .size(ControlSize::Sm)
                                .w(rems(CLEAR))
                                .h(rems(CLEAR))
                                .on_click(move |_, window, cx| {
                                    // The button leaves the tree with the shortcut.
                                    window.focus(&recorder.focus, cx);
                                    recorder.stop(false, cx);
                                    recorder.change(None, window, cx);
                                }),
                        ),
                )
        });

        div()
            .relative()
            .w_full()
            .child(field)
            .children(clear)
            .child(LiveRegion::around((self.id, "status"), status, div()).absolute())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{KeyBinding, Modifiers, TestAppContext, VisualTestContext, actions, point, px};

    use super::*;
    use crate::{
        Field,
        components::testing::{click, draw, measure, press, size_of},
    };

    actions!(shortcut_input_tests, [AppAction]);

    #[derive(Clone, Default)]
    struct Form {
        shortcut: Rc<RefCell<Option<SharedString>>>,
        changes: Rc<Cell<usize>>,
        /// Runs of the bindings of the application, and key downs that reach the
        /// element around the field.
        leaks: Rc<Cell<usize>>,
        disabled: Rc<Cell<bool>>,
        hidden: Rc<Cell<bool>>,
    }

    impl Form {
        fn value(&self) -> Option<String> {
            self.shortcut.borrow().as_ref().map(ToString::to_string)
        }

        fn set(&self, shortcut: &'static str) {
            *self.shortcut.borrow_mut() = Some(shortcut.into());
        }
    }

    fn open(cx: &mut TestAppContext, form: Form) -> &mut VisualTestContext {
        let ran = form.leaks.clone();
        cx.update(|cx| {
            crate::init(cx).unwrap();
            cx.bind_keys(
                ["ctrl-k", "f2", "a", "escape", "shift-a", "shift shift"]
                    .map(|keys| KeyBinding::new(keys, AppAction, None)),
            );
            cx.on_action(move |_: &AppAction, _| ran.set(ran.get() + 1));
        });
        draw(cx, move || {
            let (state, leaks) = (form.clone(), form.leaks.clone());
            div()
                .w(px(240.))
                .on_key_down(move |_, _, _| leaks.set(leaks.get() + 1))
                .when(!form.hidden.get(), |this| {
                    this.child(
                        ShortcutInput::new("search", "Open search")
                            .shortcut(form.shortcut.borrow().clone())
                            .disabled(form.disabled.get())
                            .on_change(move |shortcut, window, _| {
                                *state.shortcut.borrow_mut() = shortcut.clone();
                                state.changes.set(state.changes.get() + 1);
                                window.refresh();
                            }),
                    )
                })
                .child(Button::new("next", "Next"))
        })
    }

    fn tree(cx: &mut VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on")
    }

    fn is_recording(cx: &mut VisualTestContext) -> bool {
        tree(cx).contains(RECORDING)
    }

    /// Whether the focus is on the field, which only then records on Enter.
    fn field_has_focus(cx: &mut VisualTestContext) -> bool {
        press(cx, "enter");
        let recording = is_recording(cx);
        press(cx, "escape");
        recording
    }

    #[test]
    fn a_shortcut_needs_a_modifier_or_a_function_key() {
        let counts = |keys: &'static str| is_shortcut(&Keystroke::parse(keys).unwrap());
        for keys in [
            "f1",
            "f24",
            "shift-f10",
            "ctrl-k",
            "alt-enter",
            "cmd-,",
            "ctrl-shift-p",
            "ctrl-tab",
        ] {
            assert!(counts(keys), "{keys}");
        }
        for keys in [
            "a",
            "f",
            "1",
            "shift-a",
            "enter",
            "space",
            "delete",
            "shift-tab",
            "shift",
            "ctrl",
            "fn-up",
        ] {
            assert!(!counts(keys), "{keys}");
        }
    }

    #[gpui::test]
    fn records_from_enter_space_and_click(cx: &mut TestAppContext) {
        let form = Form::default();
        let cx = open(cx, form.clone());
        assert_eq!(measure(cx).0, 240.);
        assert_eq!(size_of(cx, "ruxtui-shortcut-input"), (240., 32.));

        press(cx, "tab enter");
        assert!(is_recording(cx));
        press(cx, "ctrl-shift-p");
        assert_eq!(form.value().as_deref(), Some("ctrl-shift-p"));
        assert!(!is_recording(cx));

        press(cx, "space");
        assert!(is_recording(cx));
        press(cx, "f5");
        assert_eq!(form.value().as_deref(), Some("f5"));

        click(cx, "ruxtui-shortcut-input");
        assert!(is_recording(cx));
        press(cx, "ctrl--");
        assert_eq!(form.value().as_deref(), Some("ctrl--"));
        assert_eq!(form.changes.get(), 3);
    }

    #[gpui::test]
    fn the_recorded_text_binds_the_same_keys(cx: &mut TestAppContext) {
        let form = Form::default();
        let cx = open(cx, form.clone());
        press(cx, "tab");
        for keys in ["ctrl-alt-shift-p", "cmd-,", "ctrl--", "alt-f4"] {
            press(cx, "enter");
            press(cx, keys);
            let before = form.leaks.get();
            let recorded = form.value().unwrap();
            cx.update(|_, cx| {
                let binding =
                    gpui::KeyBinding::load(&recorded, Box::new(AppAction), None, false, None, cx)
                        .expect("a binding");
                cx.bind_keys([binding]);
            });
            press(cx, keys);
            assert_eq!(form.leaks.get(), before + 1, "{recorded}");
        }
    }

    #[gpui::test]
    fn the_bindings_of_the_application_wait_while_it_records(cx: &mut TestAppContext) {
        let form = Form::default();
        let cx = open(cx, form.clone());
        press(cx, "tab enter");
        let before = form.leaks.get();
        press(cx, "a enter space shift-a");
        cx.simulate_modifiers_change(Modifiers::shift());
        cx.simulate_modifiers_change(Modifiers::none());
        assert!(is_recording(cx), "none of these is a shortcut");
        assert_eq!(form.value(), None);
        press(cx, "ctrl-k");
        assert_eq!(form.value().as_deref(), Some("ctrl-k"));
        assert_eq!(form.leaks.get(), before);

        press(cx, "enter f2");
        assert_eq!(form.leaks.get(), before + 1, "only the Enter that starts");

        // Once it is done, the application gets its keys back.
        cx.simulate_keystrokes("ctrl-k");
        assert_eq!(form.leaks.get(), before + 2);
    }

    #[gpui::test]
    fn escape_cancels(cx: &mut TestAppContext) {
        let form = Form::default();
        form.set("ctrl-j");
        let cx = open(cx, form.clone());
        press(cx, "tab enter");
        let before = form.leaks.get();
        press(cx, "escape");
        assert!(!is_recording(cx));
        assert_eq!(form.value().as_deref(), Some("ctrl-j"));
        assert_eq!(form.leaks.get(), before);
        assert!(field_has_focus(cx));
    }

    #[gpui::test]
    fn the_same_shortcut_is_no_change(cx: &mut TestAppContext) {
        let form = Form::default();
        form.set("ctrl-j");
        let cx = open(cx, form.clone());
        press(cx, "tab enter ctrl-j");
        assert!(!is_recording(cx));
        assert_eq!(form.changes.get(), 0);
    }

    #[gpui::test]
    fn tab_never_gets_stuck(cx: &mut TestAppContext) {
        let form = Form::default();
        let cx = open(cx, form.clone());
        press(cx, "tab tab");
        assert!(!field_has_focus(cx));
        press(cx, "shift-tab");
        assert!(field_has_focus(cx));

        press(cx, "enter tab");
        assert!(!is_recording(cx));
        assert!(!field_has_focus(cx));
        press(cx, "shift-tab enter shift-tab");
        assert!(!is_recording(cx));
        assert!(!field_has_focus(cx));
        assert_eq!(form.value(), None);
    }

    #[gpui::test]
    fn leaving_the_field_cancels(cx: &mut TestAppContext) {
        let form = Form::default();
        let cx = open(cx, form.clone());
        press(cx, "tab enter");
        cx.simulate_click(point(px(500.), px(500.)), Modifiers::default());
        assert!(!is_recording(cx));
        cx.simulate_keystrokes("ctrl-k");
        assert_eq!((form.value(), form.changes.get()), (None, 0));

        // Focus moved by the application.
        click(cx, "ruxtui-shortcut-input");
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        assert!(!is_recording(cx));
        cx.simulate_keystrokes("ctrl-k");
        assert_eq!(form.changes.get(), 0);
    }

    #[gpui::test]
    fn a_field_that_goes_away_gives_the_keys_back(cx: &mut TestAppContext) {
        let form = Form::default();
        let cx = open(cx, form.clone());
        press(cx, "tab enter");
        form.hidden.set(true);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let before = form.leaks.get();
        cx.simulate_keystrokes("ctrl-k");
        assert!(form.leaks.get() > before);
        assert_eq!(form.changes.get(), 0);
    }

    #[gpui::test]
    fn the_button_clears_and_gives_the_focus_back(cx: &mut TestAppContext) {
        let form = Form::default();
        form.set("ctrl-j");
        let cx = open(cx, form.clone());
        assert_eq!(size_of(cx, "ruxtui-shortcut-clear"), (24., 24.));
        click(cx, "ruxtui-shortcut-clear");
        assert_eq!((form.value(), form.changes.get()), (None, 1));
        assert!(!is_recording(cx), "clearing does not start recording");
        assert!(cx.debug_bounds("ruxtui-shortcut-clear").is_none());

        form.set("ctrl-j");
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        press(cx, "tab enter");
        assert_eq!(form.value(), None);
        assert!(field_has_focus(cx));
    }

    #[gpui::test]
    fn disabled_takes_nothing(cx: &mut TestAppContext) {
        let form = Form::default();
        let cx = open(cx, form.clone());
        press(cx, "tab enter");
        form.disabled.set(true);
        form.set("ctrl-j");
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(!is_recording(cx));
        assert!(cx.debug_bounds("ruxtui-shortcut-clear").is_none());
        click(cx, "ruxtui-shortcut-input");
        assert!(!is_recording(cx));
        cx.simulate_keystrokes("f2");
        assert_eq!(form.changes.get(), 0);
    }

    #[gpui::test]
    fn screen_readers_hear_the_label_the_shortcut_and_the_recording(cx: &mut TestAppContext) {
        let form = Form::default();
        let cx = open(cx, form.clone());
        let os = cx.update(|_, cx| cx.platform_info().os);
        let spoken = kbd::text(&"ctrl-shift-p".into(), os);
        let said = tree(cx);
        assert!(said.contains("\"label\": \"Open search\""), "{said}");
        assert!(said.contains("Not set"), "{said}");
        assert!(!said.contains(RECORDING), "{said}");

        press(cx, "tab enter");
        assert!(is_recording(cx));
        press(cx, "ctrl-shift-p");
        let said = tree(cx);
        assert!(said.contains(&format!("\"value\": \"{spoken}\"")), "{said}");
        assert!(
            said.contains(&format!("\"label\": \"{spoken}\"")),
            "announced: {said}"
        );
        assert!(said.contains("Clear shortcut for Open search"), "{said}");
    }

    #[gpui::test]
    fn follows_its_size_and_fits_a_field(cx: &mut TestAppContext) {
        for (size, height) in [(ControlSize::Sm, 28.), (ControlSize::Lg, 36.)] {
            let cx = draw(cx, move || {
                div().w(px(240.)).child(
                    ShortcutInput::new("search", "Open search")
                        .placeholder("None")
                        .shortcut(Some("ctrl-k"))
                        .invalid(true)
                        .size(size),
                )
            });
            assert_eq!(measure(cx), (240., height));
        }
        let cx = draw(cx, || {
            div().w(px(240.)).child(
                Field::new("search", "Open search")
                    .child(ShortcutInput::new("keys", "Open search")),
            )
        });
        assert_eq!(measure(cx), (240., 60.));
    }

    #[gpui::test]
    fn takes_no_keys_of_another_window(cx: &mut TestAppContext) {
        let form = Form::default();
        let cx = open(cx, form.clone());
        press(cx, "tab enter");
        cx.add_empty_window().simulate_keystrokes("ctrl-j");
        assert_eq!(form.changes.get(), 0);
    }
}
