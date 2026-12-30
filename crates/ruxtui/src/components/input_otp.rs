use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Point, Render, Role, SharedString, Styled, UTF16Selection, Window, canvas, div,
    prelude::*, px, rems,
};

use super::{
    Icon, IconName, focus,
    input::{Backspace, Copy, Delete, End, Home, KEY_CONTEXT, Left, Paste, Right, SelectAll},
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space},
};

/// Corner of the focus ring where the slot itself has a square one.
const SQUARE_RING: Pixels = px(3.);

/// Events emitted by an [`InputOtp`]. Listen with `cx.subscribe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputOtpChange {
    /// The user changed the code. Carries the characters typed so far.
    Change(SharedString),
    /// The user filled the last empty slot, or changed a full code. Comes after
    /// [`Change`](Self::Change).
    Complete(SharedString),
}

/// Field for a code of a fixed length, such as the one sent to confirm a sign in.
///
/// Like [`Input`](super::Input), it holds state, so it is a view: create it once with
/// `cx.new` and keep the [`Entity`](gpui::Entity).
///
/// It takes digits, or letters too with [`alphanumeric`](Self::alphanumeric), and drops
/// every other character. A pasted code can have spaces or hyphens, and one with the
/// full length replaces what was there. The arrows move between the slots, and typing on
/// a filled slot replaces it.
///
/// ```
/// # use gpui::{App, AppContext, Entity};
/// # use ruxtui::InputOtp;
/// # fn example(cx: &mut App) -> Entity<InputOtp> {
/// cx.new(|cx| InputOtp::new("Verification code", 6, cx).groups([3, 3]))
/// # }
/// ```
pub struct InputOtp {
    focus: FocusHandle,
    label: SharedString,
    /// Always ASCII, so that a slot is a byte.
    code: String,
    length: usize,
    groups: Vec<usize>,
    /// Slot that the next character goes to.
    active: usize,
    all_selected: bool,
    alphanumeric: bool,
    size: ControlSize,
    disabled: bool,
    invalid: bool,
}

impl EventEmitter<InputOtpChange> for InputOtp {}

impl InputOtp {
    /// Creates an empty field with `length` slots in one group. `label` is the name
    /// announced by screen readers; showing a visible label is up to the caller.
    ///
    /// # Panics
    ///
    /// If `length` is 0.
    pub fn new(label: impl Into<SharedString>, length: usize, cx: &mut Context<Self>) -> Self {
        assert!(length > 0, "a code needs at least one slot");
        Self {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            label: label.into(),
            code: String::new(),
            length,
            groups: vec![length],
            active: 0,
            all_selected: false,
            alphanumeric: false,
            size: ControlSize::default(),
            disabled: false,
            invalid: false,
        }
    }

    /// Splits the slots into groups with a dash between them.
    ///
    /// # Panics
    ///
    /// If a group is empty or the groups do not add up to the length of the code.
    pub fn groups(mut self, groups: impl Into<Vec<usize>>) -> Self {
        self.groups = groups.into();
        assert!(
            !self.groups.contains(&0) && self.groups.iter().sum::<usize>() == self.length,
            "the groups must add up to the length of the code"
        );
        self
    }

    /// Takes the letters from A to Z besides the digits.
    pub fn alphanumeric(mut self, alphanumeric: bool) -> Self {
        self.alphanumeric = alphanumeric;
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// When disabled, it takes neither focus nor edits.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the code as invalid.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Characters typed so far.
    pub fn value(&self) -> &str {
        &self.code
    }

    /// Replaces the code from code, for example with an empty one after a wrong try. It
    /// drops the characters that the field does not take and those over the length. Does
    /// not emit events.
    pub fn set_value(&mut self, value: &str, cx: &mut Context<Self>) {
        self.code = self.clean(value);
        self.code.truncate(self.length);
        self.move_to(self.code.len(), cx);
    }

    /// Enables or disables an existing field.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        cx.notify();
    }

    /// Marks an existing field as invalid or valid.
    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        self.invalid = invalid;
        cx.notify();
    }

    fn clean(&self, text: &str) -> String {
        text.chars()
            .filter(|ch| ch.is_ascii_digit() || (self.alphanumeric && ch.is_ascii_alphabetic()))
            .collect()
    }

    /// Characters that an edit replaces: the active one, or all of them.
    fn selection(&self) -> Range<usize> {
        if self.all_selected {
            0..self.code.len()
        } else {
            self.active..(self.active + 1).min(self.code.len())
        }
    }

    fn move_to(&mut self, slot: usize, cx: &mut Context<Self>) {
        self.active = slot.min(self.code.len()).min(self.length - 1);
        self.all_selected = false;
        cx.notify();
    }

    fn write(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = self.clean(text);
        if text.is_empty() {
            return;
        }
        if self.all_selected || text.len() >= self.length {
            self.code.clear();
            self.active = 0;
        }
        let start = self.active;
        let end = (start + text.len()).min(self.code.len());
        self.code.replace_range(start..end, &text);
        self.code.truncate(self.length);
        self.edited(start + text.len(), cx);
    }

    fn edited(&mut self, slot: usize, cx: &mut Context<Self>) {
        self.move_to(slot, cx);
        let code = SharedString::from(self.code.clone());
        cx.emit(InputOtpChange::Change(code.clone()));
        if code.len() == self.length {
            cx.emit(InputOtpChange::Complete(code));
        }
    }

    fn erase(&mut self, range: Range<usize>, slot: usize, cx: &mut Context<Self>) {
        if !range.is_empty() {
            self.code.replace_range(range, "");
            self.edited(slot, cx);
        }
    }

    fn backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        let selection = self.selection();
        let before = self.active.saturating_sub(1);
        if selection.is_empty() {
            self.erase(before..self.active, before, cx);
        } else if selection.end == self.code.len() {
            self.erase(selection.clone(), selection.start, cx);
        } else {
            self.erase(selection, before, cx);
        }
    }

    fn delete(&mut self, _: &Delete, _: &mut Window, cx: &mut Context<Self>) {
        let selection = self.selection();
        self.erase(selection.clone(), selection.start, cx);
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.active.saturating_sub(1), cx);
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.active + 1, cx);
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.code.len(), cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.all_selected = !self.code.is_empty();
        cx.notify();
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.code.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.code.clone()));
        }
    }

    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.write(&text, cx);
        }
    }

    fn press(&mut self, slot: usize, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        // Otherwise a focusable parent, such as a dialog, takes the focus.
        window.prevent_default();
        window.request_virtual_keyboard();
        self.move_to(slot, cx);
    }

    /// A row of joined slots, the first of which is the slot `start` of the code.
    fn group(
        &self,
        start: usize,
        count: usize,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let radius = theme.radius;
        let invalid_ring = colors
            .destructive
            .opacity(if theme.is_dark() { 0.4 } else { 0.2 });
        let border = if self.invalid {
            colors.destructive
        } else {
            colors.input
        };
        let (active_border, active_ring) = if self.invalid {
            (colors.destructive, invalid_ring)
        } else {
            (colors.ring, colors.ring.opacity(0.5))
        };
        let fill = theme.control_fill();
        let selected = colors.primary.opacity(0.2);
        let foreground = colors.foreground;
        let side = self.size.height();

        let slots = (0..count).map(|index| {
            let slot = start + index;
            let character = self.code.get(slot..slot + 1).map(str::to_string);
            let has_caret = focused && slot == self.active && character.is_none();
            div()
                .debug_selector(move || format!("ruxtui-otp-{slot}"))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(side)
                .border_y_1()
                .border_r_1()
                .border_color(border)
                .bg(if focused && self.all_selected && character.is_some() {
                    selected
                } else {
                    fill
                })
                .when(index == 0, |this| this.border_l_1().rounded_l(radius))
                .when(index + 1 == count, |this| this.rounded_r(radius))
                .when(!self.disabled, |this| {
                    this.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            this.press(slot, window, cx);
                        }),
                    )
                })
                .children(character)
                .when(has_caret, |this| {
                    this.child(div().w(px(1.)).h(space::LG).bg(foreground))
                })
        });

        // Over the slots, or the next one would cover the side of the ring.
        let active = (focused
            && !self.all_selected
            && (start..start + count).contains(&self.active))
        .then(|| {
            let index = self.active - start;
            let (is_first, is_last) = (index == 0, index + 1 == count);
            div()
                .absolute()
                .top_0()
                .left(rems(side.0 * index as f32))
                .size(side)
                .child(
                    div()
                        .debug_selector(|| "ruxtui-otp-active".into())
                        .absolute()
                        .inset_0()
                        // The left border of a slot belongs to the slot before it.
                        .when(!is_first, |this| this.left(px(-1.)))
                        .border_1()
                        .border_color(active_border)
                        .when(is_first, |this| this.rounded_l(radius))
                        .when(is_last, |this| this.rounded_r(radius))
                        .child(
                            focus::ring(active_ring, radius)
                                .when(!is_first, |this| this.rounded_l(SQUARE_RING))
                                .when(!is_last, |this| this.rounded_r(SQUARE_RING)),
                        ),
                )
        });

        div()
            .relative()
            .flex()
            .when(self.invalid, |this| {
                this.child(focus::ring(invalid_ring, radius).inset(-SQUARE_RING))
            })
            .children(slots)
            .children(active)
    }
}

/// The system edits the text through this, for dead keys, the emoji panel and virtual
/// keyboards. The code has no composed text: nothing that needs it fits a slot.
impl EntityInputHandler for InputOtp {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let end = range.end.min(self.code.len());
        let range = range.start.min(end)..end;
        adjusted_range.replace(range.clone());
        Some(self.code[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.selection(),
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(range) = range {
            self.move_to(range.start, cx);
        }
        self.write(text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        _: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Focusable for InputOtp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for InputOtp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = !self.disabled && self.focus.is_focused(window);
        let mut start = 0;
        let mut parts = Vec::new();
        for (index, &count) in self.groups.iter().enumerate() {
            if index > 0 {
                parts.push(Icon::new(IconName::Minus).into_any_element());
            }
            parts.push(self.group(start, count, focused, cx).into_any_element());
            start += count;
        }

        div()
            .id(("ruxtui-input-otp", cx.entity_id()))
            .role(Role::TextInput)
            .aria_label(self.label.clone())
            .aria_value(self.code.clone())
            .aria_description(format!("{} characters", self.length))
            .relative()
            .flex()
            .items_center()
            .gap(space::SM)
            .text_color(cx.theme().colors.foreground)
            .text_token(self.size.text())
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                let (entity, handle) = (cx.entity(), self.focus.clone());
                focus::track(this, &self.focus, cx)
                    .cursor(CursorStyle::IBeam)
                    .key_context(KEY_CONTEXT)
                    .on_action(cx.listener(Self::backspace))
                    .on_action(cx.listener(Self::delete))
                    .on_action(cx.listener(Self::left))
                    .on_action(cx.listener(Self::right))
                    .on_action(cx.listener(Self::home))
                    .on_action(cx.listener(Self::end))
                    .on_action(cx.listener(Self::select_all))
                    .on_action(cx.listener(Self::copy))
                    .on_action(cx.listener(Self::paste))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, cx| {
                                window.handle_input(
                                    &handle,
                                    ElementInputHandler::new(bounds, entity),
                                    cx,
                                );
                            },
                        )
                        .absolute()
                        .size_full(),
                    )
            })
            .children(parts)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{Entity, TestAppContext, VisualTestContext};

    use super::*;
    use crate::{
        Theme,
        components::testing::{click, draw, measure, size_of},
    };

    type Events = Rc<RefCell<Vec<InputOtpChange>>>;

    fn open(
        cx: &mut TestAppContext,
        configure: impl FnOnce(InputOtp) -> InputOtp,
    ) -> (Entity<InputOtp>, Events, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let field = cx.new(|cx| configure(InputOtp::new("Code", 6, cx)));
        let events = Events::default();
        let log = events.clone();
        cx.update(|cx| {
            cx.subscribe(&field, move |_, event, _| {
                log.borrow_mut().push(event.clone());
            })
            .detach();
        });
        let content = field.clone();
        let cx = draw(cx, move || content.clone());
        (field, events, cx)
    }

    fn code(field: &Entity<InputOtp>, cx: &mut VisualTestContext) -> String {
        field.read_with(cx, |field, _| field.value().to_string())
    }

    fn set(field: &Entity<InputOtp>, value: &str, cx: &mut VisualTestContext) {
        field.update(cx, |field, cx| field.set_value(value, cx));
        cx.run_until_parked();
    }

    fn paste(text: &str, cx: &mut VisualTestContext) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.into()));
        cx.dispatch_action(Paste);
    }

    #[gpui::test]
    fn typing_fills_the_slots_and_reports_the_full_code(cx: &mut TestAppContext) {
        use InputOtpChange::{Change, Complete};
        let (field, events, cx) = open(cx, |field| field);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("1a 2-é");
        assert_eq!(events.take(), [Change("1".into()), Change("12".into())]);
        cx.simulate_input("345");
        events.take();
        cx.simulate_input("6");
        assert_eq!(
            events.take(),
            [Change("123456".into()), Complete("123456".into())]
        );
        cx.simulate_input("7");
        assert_eq!(code(&field, cx), "123457");
    }

    #[gpui::test]
    fn letters_need_an_alphanumeric_code(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field.alphanumeric(true));
        cx.simulate_keystrokes("tab");
        cx.simulate_input("a1é-B");
        assert_eq!(code(&field, cx), "a1B");
    }

    #[gpui::test]
    fn arrows_reach_a_slot_and_typing_replaces_it(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("1234");
        for (keys, text, expected) in [
            ("home", "9", "9234"),
            ("right", "8", "9284"),
            ("left left", "7", "9784"),
            ("end left", "6", "9786"),
            ("end right right", "5", "97865"),
        ] {
            cx.simulate_keystrokes(keys);
            cx.simulate_input(text);
            assert_eq!(code(&field, cx), expected, "{keys}");
        }
    }

    #[gpui::test]
    fn backspace_and_delete_remove_characters(cx: &mut TestAppContext) {
        let (field, events, cx) = open(cx, |field| field);
        cx.simulate_keystrokes("tab backspace delete");
        assert!(events.borrow().is_empty());
        for (start, keys, expected) in [
            ("123", "backspace", "12"),
            ("123456", "backspace", "12345"),
            ("123456", "backspace backspace", "1234"),
            ("123456", "left left backspace", "12356"),
            ("123456", "left left backspace backspace", "1256"),
            ("123", "home backspace", "23"),
            ("123", "home delete", "23"),
            ("123", "delete", "123"),
        ] {
            set(&field, start, cx);
            cx.simulate_keystrokes(keys);
            assert_eq!(code(&field, cx), expected, "{keys}");
        }
    }

    #[gpui::test]
    fn a_pasted_code_replaces_the_old_one(cx: &mut TestAppContext) {
        let (field, events, cx) = open(cx, |field| field);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("999");
        paste("123 - 456\n", cx);
        assert_eq!(code(&field, cx), "123456");
        assert_eq!(
            events.borrow().last(),
            Some(&InputOtpChange::Complete("123456".into()))
        );
        paste("12345678", cx);
        assert_eq!(code(&field, cx), "123456");
        cx.simulate_keystrokes("home");
        paste("99", cx);
        assert_eq!(code(&field, cx), "993456");
        events.take();
        paste("none", cx);
        assert!(events.borrow().is_empty());
    }

    #[gpui::test]
    fn the_whole_code_can_be_selected_and_copied(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field);
        cx.simulate_keystrokes("tab");
        cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
        cx.dispatch_action(Copy);
        cx.dispatch_action(SelectAll);
        let copied = |cx: &mut VisualTestContext| {
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .unwrap()
        };
        assert_eq!(copied(cx), "before");

        cx.simulate_input("123");
        cx.dispatch_action(SelectAll);
        cx.dispatch_action(Copy);
        assert_eq!(copied(cx), "123");
        cx.simulate_input("4");
        assert_eq!(code(&field, cx), "4");
        cx.dispatch_action(SelectAll);
        cx.simulate_keystrokes("backspace");
        assert_eq!(code(&field, cx), "");
    }

    #[gpui::test]
    fn a_click_picks_a_filled_slot_or_the_first_empty_one(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field.groups([3, 3]));
        set(&field, "123", cx);
        click(cx, "ruxtui-otp-1");
        cx.simulate_input("9");
        assert_eq!(code(&field, cx), "193");
        click(cx, "ruxtui-otp-5");
        cx.simulate_input("4");
        assert_eq!(code(&field, cx), "1934");
    }

    #[gpui::test]
    fn code_changes_the_value_without_an_event(cx: &mut TestAppContext) {
        let (field, events, cx) = open(cx, |field| field);
        set(&field, "12-34567", cx);
        assert_eq!(code(&field, cx), "123456");
        assert!(events.borrow().is_empty());
        set(&field, "", cx);
        cx.simulate_keystrokes("tab");
        cx.simulate_input("1");
        assert_eq!(code(&field, cx), "1");
    }

    #[gpui::test]
    fn takes_nothing_while_disabled(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field.disabled(true));
        click(cx, "ruxtui-otp-0");
        cx.simulate_keystrokes("tab");
        cx.simulate_input("1");
        assert_eq!(code(&field, cx), "");
        field.update(cx, |field, cx| field.set_disabled(false, cx));
        cx.run_until_parked();
        click(cx, "ruxtui-otp-0");
        cx.simulate_input("1");
        assert_eq!(code(&field, cx), "1");
    }

    #[gpui::test]
    fn slots_are_as_tall_as_an_input(cx: &mut TestAppContext) {
        for size in [ControlSize::Sm, ControlSize::Md, ControlSize::Lg] {
            let side = size.height().0 * 16.;
            let (_, _, cx) = open(cx, |field| field.size(size));
            assert_eq!(measure(cx), (side * 6., side));
            assert_eq!(size_of(cx, "ruxtui-otp-3"), (side, side));
            // Two gaps and the dash.
            let (_, _, cx) = open(cx, |field| field.size(size).groups([3, 3]));
            assert_eq!(measure(cx), (side * 6. + 8. + 16. + 8., side));
        }
    }

    #[gpui::test]
    fn the_active_outline_covers_the_borders_of_its_slot(cx: &mut TestAppContext) {
        let (_, _, cx) = open(cx, |field| field);
        click(cx, "ruxtui-otp-0");
        assert_eq!(size_of(cx, "ruxtui-otp-active"), (32., 32.));
        cx.simulate_input("1");
        assert_eq!(size_of(cx, "ruxtui-otp-active"), (33., 32.));
        cx.dispatch_action(SelectAll);
        assert!(cx.debug_bounds("ruxtui-otp-active").is_none());
    }

    #[gpui::test]
    fn the_system_edits_the_code(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field);
        set(&field, "1234", cx);
        cx.update(|window, cx| {
            field.update(cx, |field, cx| {
                let mut adjusted = None;
                let text = field.text_for_range(2..9, &mut adjusted, window, cx);
                assert_eq!((text.as_deref(), adjusted), (Some("34"), Some(2..4)));
                let selection = field.selected_text_range(false, window, cx).unwrap();
                assert_eq!(selection.range, 4..4);
                field.replace_and_mark_text_in_range(None, "5", None, window, cx);
                assert_eq!(field.value(), "1234");
                field.replace_text_in_range(Some(1..2), "9", window, cx);
                assert_eq!(field.value(), "1934");
                assert_eq!(field.marked_text_range(window, cx), None);
            });
        });
    }

    #[gpui::test]
    fn draws_every_state_in_both_themes(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field.invalid(true).groups([2, 4]));
        for theme in [Theme::dark(), Theme::light()] {
            cx.update(|_, cx| theme.apply(cx));
            cx.simulate_keystrokes("tab");
            cx.simulate_input("12");
            field.update(cx, |field, cx| field.set_invalid(false, cx));
            cx.dispatch_action(SelectAll);
            cx.run_until_parked();
        }
        // The second round replaces the selected code.
        assert_eq!(code(&field, cx), "12");
    }

    #[gpui::test]
    fn screen_readers_get_one_text_field(cx: &mut TestAppContext) {
        let (field, _, cx) = open(cx, |field| field);
        set(&field, "123", cx);
        cx.simulate_accessibility_activation();
        cx.simulate_keystrokes("tab");
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        for part in [
            r#""role": "TextInput""#,
            r#""label": "Code""#,
            r#""value": "123""#,
            "6 characters",
        ] {
            assert!(tree.contains(part), "{part} in {tree}");
        }
    }

    #[test]
    #[should_panic(expected = "add up")]
    fn refuses_groups_of_another_length() {
        let mut cx = TestAppContext::single();
        cx.new(|cx| InputOtp::new("Code", 6, cx).groups([3, 2]));
    }

    #[test]
    #[should_panic(expected = "at least one slot")]
    fn refuses_an_empty_code() {
        let mut cx = TestAppContext::single();
        cx.new(|cx| InputOtp::new("Code", 0, cx));
    }
}
