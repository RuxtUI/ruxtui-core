use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, Element, ElementId,
    ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    GlobalElementId, InspectorElementId, IntoElement, KeyBinding, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, ParentElement, Pixels, Point, Render,
    Role, ShapedLine, SharedString, Style, Styled, TextAlign, TextRun, UTF16Selection,
    UnderlineStyle, Window, actions, div, fill, point, prelude::*, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    ActiveTheme,
    components::{
        focus,
        history::{History, Snapshot},
    },
    tokens::{ControlSize, TextToken as _},
};

const KEY_CONTEXT: &str = "RuxtuiInput";
const CARET_WIDTH: Pixels = px(1.5);

actions!(
    ruxtui_input,
    [
        Backspace,
        Delete,
        DeleteWordLeft,
        DeleteWordRight,
        Left,
        Right,
        WordLeft,
        WordRight,
        Home,
        End,
        SelectLeft,
        SelectRight,
        SelectWordLeft,
        SelectWordRight,
        SelectHome,
        SelectEnd,
        SelectAll,
        Copy,
        Cut,
        Paste,
        Undo,
        Redo,
        Submit,
    ]
);

/// Registers the field's key bindings, active only while it is focused.
pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("shift-backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-home", SelectHome, context),
        KeyBinding::new("shift-end", SelectEnd, context),
        KeyBinding::new("enter", Submit, context),
    ]);

    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-a", SelectAll, context),
            KeyBinding::new("cmd-c", Copy, context),
            KeyBinding::new("cmd-x", Cut, context),
            KeyBinding::new("cmd-v", Paste, context),
            KeyBinding::new("cmd-z", Undo, context),
            KeyBinding::new("cmd-shift-z", Redo, context),
            KeyBinding::new("cmd-left", Home, context),
            KeyBinding::new("cmd-right", End, context),
            KeyBinding::new("cmd-shift-left", SelectHome, context),
            KeyBinding::new("cmd-shift-right", SelectEnd, context),
            KeyBinding::new("alt-left", WordLeft, context),
            KeyBinding::new("alt-right", WordRight, context),
            KeyBinding::new("alt-shift-left", SelectWordLeft, context),
            KeyBinding::new("alt-shift-right", SelectWordRight, context),
            KeyBinding::new("alt-backspace", DeleteWordLeft, context),
            KeyBinding::new("alt-delete", DeleteWordRight, context),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-a", SelectAll, context),
            KeyBinding::new("ctrl-c", Copy, context),
            KeyBinding::new("ctrl-x", Cut, context),
            KeyBinding::new("ctrl-v", Paste, context),
            KeyBinding::new("ctrl-z", Undo, context),
            KeyBinding::new("ctrl-shift-z", Redo, context),
            KeyBinding::new("ctrl-y", Redo, context),
            KeyBinding::new("ctrl-left", WordLeft, context),
            KeyBinding::new("ctrl-right", WordRight, context),
            KeyBinding::new("ctrl-shift-left", SelectWordLeft, context),
            KeyBinding::new("ctrl-shift-right", SelectWordRight, context),
            KeyBinding::new("ctrl-backspace", DeleteWordLeft, context),
            KeyBinding::new("ctrl-delete", DeleteWordRight, context),
        ]);
    }
}

/// Events emitted by an [`Input`]. Listen with `cx.subscribe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputChange {
    /// The user changed the text. Carries the new value.
    Change(SharedString),
    /// Enter was pressed.
    Submit,
}

/// Single-line text field.
///
/// Unlike the other components it holds state (text, caret, selection), so it is a
/// view: create it once with `cx.new` and keep the [`Entity`].
///
/// ```
/// # use gpui::{App, AppContext, Entity};
/// # use ruxtui::Input;
/// # fn example(cx: &mut App) -> Entity<Input> {
/// cx.new(|cx| Input::new("Email", cx).placeholder("name@company.com"))
/// # }
/// ```
pub struct Input {
    focus: FocusHandle,
    label: SharedString,
    value: SharedString,
    placeholder: SharedString,
    size: ControlSize,
    disabled: bool,
    invalid: bool,
    /// In bytes of `value`, always on character boundaries.
    selection: Range<usize>,
    selection_reversed: bool,
    /// Text being composed by the IME, such as a pending accent.
    marked: Option<Range<usize>>,
    history: History,
    selecting: bool,
    scroll: Pixels,
    layout: Option<InputLayout>,
}

/// Geometry of the last frame, to map pointer positions to text.
struct InputLayout {
    line: ShapedLine,
    /// Where the text starts, with scrolling already applied.
    text_left: Pixels,
}

impl EventEmitter<InputChange> for Input {}

impl Input {
    /// Creates an empty field. `label` is the name announced by screen readers; showing
    /// a visible label is up to the caller.
    pub fn new(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            label: label.into(),
            value: SharedString::default(),
            placeholder: SharedString::default(),
            size: ControlSize::default(),
            disabled: false,
            invalid: false,
            selection: 0..0,
            selection_reversed: false,
            marked: None,
            history: History::default(),
            selecting: false,
            scroll: px(0.),
            layout: None,
        }
    }

    /// Sets the text shown while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the initial text.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.replace_value(value.into());
        self
    }

    /// When disabled, it takes neither focus nor edits.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the content as invalid.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Current text.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// Replaces the text from code and clears the undo history. Does not emit
    /// [`InputChange::Change`].
    pub fn set_value(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.replace_value(value.into());
        cx.notify();
    }

    /// Enables or disables an existing field.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        self.selecting = false;
        cx.notify();
    }

    /// Marks an existing field as invalid or valid.
    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        self.invalid = invalid;
        cx.notify();
    }

    fn replace_value(&mut self, value: SharedString) {
        self.value = single_line(&value).into();
        self.selection = self.value.len()..self.value.len();
        self.selection_reversed = false;
        self.marked = None;
        self.history = History::default();
    }

    fn cursor(&self) -> usize {
        if self.selection_reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selection = offset..offset;
        self.selection_reversed = false;
        self.history.close_step();
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        let anchor = if self.selection_reversed {
            self.selection.end
        } else {
            self.selection.start
        };
        self.selection_reversed = offset < anchor;
        self.selection = offset.min(anchor)..offset.max(anchor);
        self.history.close_step();
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn select_range(&mut self, range: Range<usize>, window: &Window, cx: &mut Context<Self>) {
        self.move_to(range.start, window, cx);
        self.select_to(range.end, window, cx);
    }

    /// Deletes the selection or, without one, from the caret to `target`.
    fn delete_to(&mut self, target: usize, window: &mut Window, cx: &mut Context<Self>) {
        let range = if self.selection.is_empty() {
            let caret = self.cursor();
            caret.min(target)..caret.max(target)
        } else {
            self.selection.clone()
        };
        if !range.is_empty() {
            let range = self.range_to_utf16(&range);
            self.replace_text_in_range(Some(range), "", window, cx);
        }
    }

    fn previous_char(&self) -> usize {
        previous_grapheme(&self.value, self.cursor())
    }

    fn next_char(&self) -> usize {
        next_grapheme(&self.value, self.cursor())
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        let target = if self.selection.is_empty() {
            self.previous_char()
        } else {
            self.selection.start
        };
        self.move_to(target, window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        let target = if self.selection.is_empty() {
            self.next_char()
        } else {
            self.selection.end
        };
        self.move_to(target, window, cx);
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(previous_word(&self.value, self.cursor()), window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(next_word(&self.value, self.cursor()), window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.value.len(), window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_char(), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_char(), window, cx);
    }

    fn select_word_left(
        &mut self,
        _: &SelectWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(previous_word(&self.value, self.cursor()), window, cx);
    }

    fn select_word_right(
        &mut self,
        _: &SelectWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(next_word(&self.value, self.cursor()), window, cx);
    }

    fn select_home(&mut self, _: &SelectHome, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(0, window, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.value.len(), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.select_range(0..self.value.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_to(self.previous_char(), window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_to(self.next_char(), window, cx);
    }

    fn delete_word_left(
        &mut self,
        _: &DeleteWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_to(previous_word(&self.value, self.cursor()), window, cx);
    }

    fn delete_word_right(
        &mut self,
        _: &DeleteWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_to(next_word(&self.value, self.cursor()), window, cx);
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        self.copy_selection(cx);
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if self.copy_selection(cx) {
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn copy_selection(&self, cx: &mut Context<Self>) -> bool {
        if self.selection.is_empty() {
            return false;
        }
        let text = self.value[self.selection.clone()].to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }

    fn paste_clipboard(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.history.undo(self.snapshot());
        self.restore(step, window, cx);
    }

    fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.history.redo(self.snapshot());
        self.restore(step, window, cx);
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            value: self.value.clone(),
            selection: self.selection.clone(),
            selection_reversed: self.selection_reversed,
        }
    }

    fn restore(&mut self, step: Option<Snapshot>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(step) = step else { return };
        self.value = step.value;
        self.selection = step.selection;
        self.selection_reversed = step.selection_reversed;
        self.marked = None;
        cx.emit(InputChange::Change(self.value.clone()));
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(InputChange::Submit);
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.request_virtual_keyboard();
        let offset = self.offset_at(event.position.x);
        match event.click_count {
            1 => {
                self.selecting = true;
                if event.modifiers.shift {
                    self.select_to(offset, window, cx);
                } else {
                    self.move_to(offset, window, cx);
                }
            }
            2 => self.select_range(word_at(&self.value, offset), window, cx),
            _ => self.select_range(0..self.value.len(), window, cx),
        }
    }

    fn offset_at(&self, x: Pixels) -> usize {
        match &self.layout {
            Some(layout) if !self.value.is_empty() => {
                layout.line.closest_index_for_x(x - layout.text_left)
            }
            _ => 0,
        }
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf16 = 0;
        for (index, ch) in self.value.char_indices() {
            if utf16 >= offset {
                return index;
            }
            utf16 += ch.len_utf16();
        }
        self.value.len()
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        utf16_len(&self.value[..range.start])..utf16_len(&self.value[..range.end])
    }

    /// Replaces a range of the text and returns where the new text landed.
    fn splice(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Range<usize> {
        let range = range_utf16
            .map(|range| self.range_from_utf16(&range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection.clone());
        let text = single_line(text);
        let value = [&self.value[..range.start], &text, &self.value[range.end..]].concat();
        if value != self.value.as_ref() {
            self.history
                .record(self.snapshot(), &range, &text, self.marked.is_some());
            self.value = value.into();
            cx.emit(InputChange::Change(self.value.clone()));
        }
        range.start..range.start + text.len()
    }
}

impl EntityInputHandler for Input {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range);
        adjusted_range.replace(self.range_to_utf16(&range));
        Some(self.value[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selection),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_range(self.range_from_utf16(&range), window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(utf16_len(&self.value))
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inserted = self.splice(range, text, cx);
        self.selection = inserted.end..inserted.end;
        self.selection_reversed = false;
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inserted = self.splice(range, new_text, cx);
        // The selection requested by the IME is relative to the inserted text.
        self.selection = new_selected_range.map_or(inserted.end..inserted.end, |selected| {
            let start = utf16_len(&self.value[..inserted.start]);
            let selected = self.range_from_utf16(&(start + selected.start..start + selected.end));
            selected.start.min(inserted.end)..selected.end.min(inserted.end)
        });
        self.selection_reversed = false;
        self.marked = (!inserted.is_empty()).then_some(inserted);
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range);
        let layout = self.layout.as_ref()?;
        let x = |index| layout.text_left + layout.line.x_for_index(index);
        Some(Bounds::from_corners(
            point(x(range.start), bounds.top()),
            point(x(range.end), bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(utf16_len(&self.value[..self.offset_at(point.x)]))
    }
}

impl Focusable for Input {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Input {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let focused = !self.disabled && self.focus.is_focused(window);
        let (border, ring) = if self.invalid {
            let alpha = if theme.is_dark() { 0.4 } else { 0.2 };
            (colors.destructive, Some(colors.destructive.opacity(alpha)))
        } else if focused {
            (colors.ring, Some(colors.ring.opacity(0.5)))
        } else {
            (colors.input, None)
        };
        let fill = if self.disabled {
            colors.input.opacity(0.5)
        } else {
            theme.control_fill()
        };
        let radius = theme.radius;

        div()
            .id(("ruxtui-input", cx.entity_id()))
            .role(Role::TextInput)
            .aria_label(self.label.clone())
            .aria_value(self.value.clone())
            .aria_placeholder(self.placeholder.clone())
            .flex()
            .items_center()
            .w_full()
            .h(self.size.height())
            .px(ControlSize::PADDING)
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(fill)
            .text_color(colors.foreground)
            .text_token(self.size.text())
            .when_some(ring, |this, color| this.child(focus::ring(color, radius)))
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                focus::track(this, &self.focus, cx)
                    .key_context(KEY_CONTEXT)
                    .cursor(CursorStyle::IBeam)
                    .on_action(cx.listener(Self::backspace))
                    .on_action(cx.listener(Self::delete))
                    .on_action(cx.listener(Self::delete_word_left))
                    .on_action(cx.listener(Self::delete_word_right))
                    .on_action(cx.listener(Self::left))
                    .on_action(cx.listener(Self::right))
                    .on_action(cx.listener(Self::word_left))
                    .on_action(cx.listener(Self::word_right))
                    .on_action(cx.listener(Self::home))
                    .on_action(cx.listener(Self::end))
                    .on_action(cx.listener(Self::select_left))
                    .on_action(cx.listener(Self::select_right))
                    .on_action(cx.listener(Self::select_word_left))
                    .on_action(cx.listener(Self::select_word_right))
                    .on_action(cx.listener(Self::select_home))
                    .on_action(cx.listener(Self::select_end))
                    .on_action(cx.listener(Self::select_all))
                    .on_action(cx.listener(Self::copy))
                    .on_action(cx.listener(Self::cut))
                    .on_action(cx.listener(Self::paste_clipboard))
                    .on_action(cx.listener(Self::undo))
                    .on_action(cx.listener(Self::redo))
                    .on_action(cx.listener(Self::submit))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            })
            .child(InputText { input: cx.entity() })
    }
}

/// Paints text, selection and caret, with horizontal scrolling.
struct InputText {
    input: Entity<Input>,
}

struct InputTextPrepaint {
    line: ShapedLine,
    text_left: Pixels,
    selection: PaintQuad,
    caret: PaintQuad,
}

impl Element for InputText {
    type RequestLayoutState = ();
    type PrepaintState = InputTextPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> InputTextPrepaint {
        let colors = &cx.theme().colors;
        let (caret_color, selection_color, placeholder_color) = (
            colors.foreground,
            colors.primary.opacity(0.2),
            colors.muted_foreground,
        );
        let input = self.input.read(cx);
        let style = window.text_style();
        let (text, color) = if input.value.is_empty() {
            (input.placeholder.clone(), placeholder_color)
        } else {
            (input.value.clone(), style.color)
        };

        let run = |len, underlined: bool| TextRun {
            len,
            font: style.font(),
            color,
            background_color: None,
            underline: underlined.then_some(UnderlineStyle {
                color: Some(color),
                thickness: px(1.),
                wavy: false,
            }),
            strikethrough: None,
        };
        let marked = input.marked.clone().unwrap_or(0..0);
        let runs: Vec<_> = [
            run(marked.start, false),
            run(marked.len(), true),
            run(text.len() - marked.end, false),
        ]
        .into_iter()
        .filter(|run| run.len > 0)
        .collect();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(text, font_size, &runs, None);

        // Scroll just enough to keep the caret visible, leaving no gap at the end.
        let caret_x = line.x_for_index(input.cursor());
        let visible = bounds.size.width - CARET_WIDTH;
        let content = if input.value.is_empty() {
            px(0.)
        } else {
            line.width()
        };
        let scroll = input
            .scroll
            .min(caret_x)
            .max(caret_x - visible)
            .min(content - visible)
            .max(px(0.));
        let text_left = bounds.left() - scroll;

        let selection = fill(
            Bounds::from_corners(
                point(
                    text_left + line.x_for_index(input.selection.start),
                    bounds.top(),
                ),
                point(
                    text_left + line.x_for_index(input.selection.end),
                    bounds.bottom(),
                ),
            ),
            selection_color,
        );
        let inset = bounds.size.height * 0.1;
        let caret = fill(
            Bounds::new(
                point(text_left + caret_x, bounds.top() + inset),
                size(CARET_WIDTH, bounds.size.height - inset * 2.),
            ),
            caret_color,
        );
        self.input.update(cx, |input, _| input.scroll = scroll);

        InputTextPrepaint {
            line,
            text_left,
            selection,
            caret,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut InputTextPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let input = self.input.read(cx);
        let focus = input.focus.clone();
        let focused = !input.disabled && focus.is_focused(window);
        let has_selection = !input.selection.is_empty();
        let selecting = input.selecting;

        if !input.disabled {
            window.handle_input(
                &focus,
                ElementInputHandler::new(bounds, self.input.clone()),
                cx,
            );
        }

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if focused && has_selection {
                window.paint_quad(prepaint.selection.clone());
            }
            let origin = point(prepaint.text_left, bounds.top());
            let line_height = window.line_height();
            // A failure here is glyph rasterization; the next frame tries again.
            let _ = prepaint
                .line
                .paint(origin, line_height, TextAlign::Left, None, window, cx);
            if focused && !has_selection {
                window.paint_quad(prepaint.caret.clone());
            }
        });

        // Window listeners, so selecting continues with the pointer outside the field.
        if selecting {
            let input = self.input.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, _, window, cx| {
                input.update(cx, |input, cx| {
                    if input.selecting {
                        input.select_to(input.offset_at(event.position.x), window, cx);
                    }
                });
            });
            let input = self.input.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                input.update(cx, |input, _| input.selecting = false);
            });
        }

        let layout = InputLayout {
            line: prepaint.line.clone(),
            text_left: prepaint.text_left,
        };
        self.input
            .update(cx, |input, _| input.layout = Some(layout));
    }
}

fn single_line(text: &str) -> String {
    text.replace("\r\n", " ").replace(['\n', '\r'], " ")
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn previous_grapheme(text: &str, offset: usize) -> usize {
    text[..offset]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(index, _)| index)
}

fn next_grapheme(text: &str, offset: usize) -> usize {
    text[offset..]
        .graphemes(true)
        .next()
        .map_or(offset, |grapheme| offset + grapheme.len())
}

fn previous_word(text: &str, offset: usize) -> usize {
    text.unicode_word_indices()
        .map(|(index, _)| index)
        .take_while(|index| *index < offset)
        .last()
        .unwrap_or(0)
}

fn next_word(text: &str, offset: usize) -> usize {
    text.unicode_word_indices()
        .map(|(index, word)| index + word.len())
        .find(|end| *end > offset)
        .unwrap_or(text.len())
}

fn word_at(text: &str, offset: usize) -> Range<usize> {
    text.split_word_bound_indices()
        .map(|(index, word)| index..index + word.len())
        .find(|range| range.contains(&offset))
        .unwrap_or(offset..text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphemes_are_never_split() {
        let text = "ae\u{301}👩‍💻";
        assert_eq!(next_grapheme(text, 0), 1);
        assert_eq!(next_grapheme(text, 1), 4);
        assert_eq!(next_grapheme(text, 4), text.len());
        assert_eq!(previous_grapheme(text, text.len()), 4);
        assert_eq!(previous_grapheme(text, 4), 1);
        assert_eq!(previous_grapheme(text, 0), 0);
    }

    #[test]
    fn word_boundaries() {
        let text = "olá, mundo novo";
        assert_eq!(previous_word(text, text.len()), 12);
        assert_eq!(previous_word(text, 12), 6);
        assert_eq!(previous_word(text, 0), 0);
        assert_eq!(next_word(text, 0), 4);
        assert_eq!(next_word(text, 4), 11);
        assert_eq!(next_word(text, text.len()), text.len());
        assert_eq!(&text[word_at(text, 7)], "mundo");
        assert_eq!(word_at("", 0), 0..0);
    }
}
