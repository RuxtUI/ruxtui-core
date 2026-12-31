//! Text editing shared by the single-line and the multi-line field.

use std::ops::Range;

use gpui::{
    ClipboardItem, Context, Div, Entity, EntityInputHandler, EventEmitter, Focusable, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Stateful, TextRun,
    TextStyle, UTF16Selection, UnderlineStyle, Window, prelude::*, px,
};

use super::{
    history::{History, Snapshot},
    input::{
        Backspace, Copy, Cut, Delete, DeleteWordLeft, DeleteWordRight, End, Home, InputChange,
        Left, Paste, Redo, Right, SelectAll, SelectEnd, SelectHome, SelectLeft, SelectRight,
        SelectWordLeft, SelectWordRight, Undo, WordLeft, WordRight, next_grapheme, next_word,
        previous_grapheme, previous_word, word_at,
    },
};

/// Text, caret and selection of a field.
#[derive(Default)]
pub(super) struct TextBuffer {
    pub(super) value: SharedString,
    /// In bytes of `value`, always on character boundaries.
    pub(super) selection: Range<usize>,
    pub(super) selection_reversed: bool,
    /// Text being composed by the IME, such as a pending accent.
    pub(super) marked: Option<Range<usize>>,
    /// Whether the pointer is dragging a selection.
    pub(super) selecting: bool,
    history: History,
}

impl TextBuffer {
    pub(super) fn new(value: SharedString) -> Self {
        Self {
            selection: value.len()..value.len(),
            value,
            ..Self::default()
        }
    }

    pub(super) fn cursor(&self) -> usize {
        if self.selection_reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    pub(super) fn select(&mut self, anchor: usize, cursor: usize) {
        self.selection = anchor.min(cursor)..anchor.max(cursor);
        self.selection_reversed = cursor < anchor;
        self.history.close_step();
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

    pub(super) fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    pub(super) fn offset_to_utf16(&self, offset: usize) -> usize {
        utf16_len(&self.value[..offset])
    }

    pub(super) fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    pub(super) fn utf16_len(&self) -> usize {
        utf16_len(&self.value)
    }

    pub(super) fn text_for_range(
        &self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
    ) -> String {
        let range = self.range_from_utf16(&range);
        adjusted_range.replace(self.range_to_utf16(&range));
        self.value[range].to_string()
    }

    pub(super) fn utf16_selection(&self) -> UTF16Selection {
        UTF16Selection {
            range: self.range_to_utf16(&self.selection),
            reversed: self.selection_reversed,
        }
    }

    pub(super) fn utf16_marked(&self) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            value: self.value.clone(),
            selection: self.selection.clone(),
            selection_reversed: self.selection_reversed,
        }
    }

    /// Replaces a range of the text. Returns where the new text landed and whether the
    /// value changed.
    fn splice(&mut self, range_utf16: Option<Range<usize>>, text: &str) -> (Range<usize>, bool) {
        let range = range_utf16
            .map(|range| self.range_from_utf16(&range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection.clone());
        let value = [&self.value[..range.start], text, &self.value[range.end..]].concat();
        let changed = value != self.value.as_ref();
        if changed {
            self.history
                .record(self.snapshot(), &range, text, self.marked.is_some());
            self.value = value.into();
        }
        (range.start..range.start + text.len(), changed)
    }
}

/// A field that edits a [`TextBuffer`]. The defaults treat the text as one line.
pub(super) trait TextEditor:
    EntityInputHandler + EventEmitter<InputChange> + Focusable
{
    fn buffer(&self) -> &TextBuffer;

    fn buffer_mut(&mut self) -> &mut TextBuffer;

    /// Turns any text into text that the field accepts.
    fn clean(text: &str) -> String;

    fn offset_at(&self, position: Point<Pixels>, window: &Window) -> usize;

    /// What a triple click at `offset` selects.
    fn paragraph_at(&self, _offset: usize) -> Range<usize> {
        0..self.buffer().value.len()
    }

    /// Whether the user can change the text.
    fn is_editable(&self) -> bool {
        true
    }

    /// Called after every change of the caret.
    fn caret_moved(&mut self) {}

    fn go_to_line_start(&mut self, extend: bool, window: &Window, cx: &mut Context<Self>) {
        self.go_to(0, extend, window, cx);
    }

    fn go_to_line_end(&mut self, extend: bool, window: &Window, cx: &mut Context<Self>) {
        self.go_to(self.buffer().value.len(), extend, window, cx);
    }

    fn go_to_point(
        &mut self,
        position: Point<Pixels>,
        extend: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.go_to(self.offset_at(position, window), extend, window, cx);
    }

    /// Moves the caret, or the end of the selection when `extend` is true.
    fn go_to(&mut self, offset: usize, extend: bool, window: &Window, cx: &mut Context<Self>) {
        let buffer = self.buffer();
        let anchor = match (extend, buffer.selection_reversed) {
            (false, _) => offset,
            (true, true) => buffer.selection.end,
            (true, false) => buffer.selection.start,
        };
        self.select(anchor, offset, window, cx);
    }

    fn select(&mut self, anchor: usize, cursor: usize, window: &Window, cx: &mut Context<Self>) {
        self.buffer_mut().select(anchor, cursor);
        self.caret_moved();
        window.notify_text_selection_changed(&self.focus_handle(cx));
        cx.notify();
    }

    fn text_changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.caret_moved();
        window.notify_text_input_changed(&self.focus_handle(cx));
        cx.notify();
    }

    fn replace_value(&mut self, value: &str) {
        *self.buffer_mut() = TextBuffer::new(Self::clean(value).into());
        self.caret_moved();
    }

    fn splice(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Range<usize> {
        let (inserted, changed) = self.buffer_mut().splice(range_utf16, &Self::clean(text));
        if changed {
            cx.emit(InputChange::Change(self.buffer().value.clone()));
        }
        inserted
    }

    /// Inserts text over `range_utf16`, the composed text or the selection.
    fn insert(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_editable() {
            return;
        }
        let inserted = self.splice(range_utf16, text, cx);
        let buffer = self.buffer_mut();
        buffer.selection = inserted.end..inserted.end;
        buffer.selection_reversed = false;
        buffer.marked = None;
        self.text_changed(window, cx);
    }

    /// Like [`Self::insert`], for text that the input method can still change.
    fn compose(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        selected_utf16: Option<Range<usize>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_editable() {
            return;
        }
        let inserted = self.splice(range_utf16, text, cx);
        let buffer = self.buffer_mut();
        // The selection requested by the IME is relative to the inserted text.
        buffer.selection = selected_utf16.map_or(inserted.end..inserted.end, |selected| {
            let start = buffer.offset_to_utf16(inserted.start);
            let selected = buffer.range_from_utf16(&(start + selected.start..start + selected.end));
            selected.start.min(inserted.end)..selected.end.min(inserted.end)
        });
        buffer.selection_reversed = false;
        buffer.marked = (!inserted.is_empty()).then_some(inserted);
        self.text_changed(window, cx);
    }

    fn stop_composing(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.buffer_mut().marked = None;
        self.text_changed(window, cx);
    }

    /// Deletes the selection or, without one, from the caret to `target`.
    fn delete_to(&mut self, target: usize, window: &Window, cx: &mut Context<Self>) {
        let buffer = self.buffer();
        let range = if buffer.selection.is_empty() {
            let caret = buffer.cursor();
            caret.min(target)..caret.max(target)
        } else {
            buffer.selection.clone()
        };
        if !range.is_empty() {
            let range = buffer.range_to_utf16(&range);
            self.insert(Some(range), "", window, cx);
        }
    }

    fn previous_char(&self) -> usize {
        previous_grapheme(&self.buffer().value, self.buffer().cursor())
    }

    fn next_char(&self) -> usize {
        next_grapheme(&self.buffer().value, self.buffer().cursor())
    }

    fn word_before(&self) -> usize {
        previous_word(&self.buffer().value, self.buffer().cursor())
    }

    fn word_after(&self) -> usize {
        next_word(&self.buffer().value, self.buffer().cursor())
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        let selection = &self.buffer().selection;
        let target = if selection.is_empty() {
            self.previous_char()
        } else {
            selection.start
        };
        self.go_to(target, false, window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        let selection = &self.buffer().selection;
        let target = if selection.is_empty() {
            self.next_char()
        } else {
            selection.end
        };
        self.go_to(target, false, window, cx);
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(self.word_before(), false, window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(self.word_after(), false, window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_line_start(false, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_line_end(false, window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(self.previous_char(), true, window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(self.next_char(), true, window, cx);
    }

    fn select_word_left(
        &mut self,
        _: &SelectWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_to(self.word_before(), true, window, cx);
    }

    fn select_word_right(
        &mut self,
        _: &SelectWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_to(self.word_after(), true, window, cx);
    }

    fn select_home(&mut self, _: &SelectHome, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_line_start(true, window, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_line_end(true, window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.select(0, self.buffer().value.len(), window, cx);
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
        self.delete_to(self.word_before(), window, cx);
    }

    fn delete_word_right(
        &mut self,
        _: &DeleteWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_to(self.word_after(), window, cx);
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        self.copy_selection(cx);
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if self.copy_selection(cx) {
            self.insert(None, "", window, cx);
        }
    }

    fn copy_selection(&self, cx: &mut Context<Self>) -> bool {
        let buffer = self.buffer();
        if buffer.selection.is_empty() {
            return false;
        }
        let text = buffer.value[buffer.selection.clone()].to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }

    fn paste_clipboard(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.insert(None, &text, window, cx);
        }
    }

    fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_editable() {
            return;
        }
        let current = self.buffer().snapshot();
        let step = self.buffer_mut().history.undo(current);
        self.restore(step, window, cx);
    }

    fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_editable() {
            return;
        }
        let current = self.buffer().snapshot();
        let step = self.buffer_mut().history.redo(current);
        self.restore(step, window, cx);
    }

    fn restore(&mut self, step: Option<Snapshot>, window: &Window, cx: &mut Context<Self>) {
        let Some(step) = step else { return };
        cx.emit(InputChange::Change(step.value.clone()));
        let buffer = self.buffer_mut();
        buffer.value = step.value;
        buffer.selection = step.selection;
        buffer.selection_reversed = step.selection_reversed;
        buffer.marked = None;
        self.text_changed(window, cx);
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.request_virtual_keyboard();
        if event.click_count == 1 {
            self.buffer_mut().selecting = true;
            self.go_to_point(event.position, event.modifiers.shift, window, cx);
            return;
        }
        let offset = self.offset_at(event.position, window);
        let paragraph = self.paragraph_at(offset);
        let range = if event.click_count == 2 {
            let word = word_at(
                &self.buffer().value[paragraph.clone()],
                offset - paragraph.start,
            );
            paragraph.start + word.start..paragraph.start + word.end
        } else {
            paragraph
        };
        self.select(range.start, range.end, window, cx);
    }
}

/// Adds the keyboard and mouse editing that every field has.
pub(super) fn with_editing<T: TextEditor>(
    element: Stateful<Div>,
    cx: &Context<T>,
) -> Stateful<Div> {
    with_keys(element, cx).on_mouse_down(MouseButton::Left, cx.listener(T::on_mouse_down))
}

/// Only the keyboard, for an element around the field that has the focus instead of it.
pub(super) fn with_keys<T: TextEditor>(element: Stateful<Div>, cx: &Context<T>) -> Stateful<Div> {
    element
        .on_action(cx.listener(T::backspace))
        .on_action(cx.listener(T::delete))
        .on_action(cx.listener(T::delete_word_left))
        .on_action(cx.listener(T::delete_word_right))
        .on_action(cx.listener(T::left))
        .on_action(cx.listener(T::right))
        .on_action(cx.listener(T::word_left))
        .on_action(cx.listener(T::word_right))
        .on_action(cx.listener(T::home))
        .on_action(cx.listener(T::end))
        .on_action(cx.listener(T::select_left))
        .on_action(cx.listener(T::select_right))
        .on_action(cx.listener(T::select_word_left))
        .on_action(cx.listener(T::select_word_right))
        .on_action(cx.listener(T::select_home))
        .on_action(cx.listener(T::select_end))
        .on_action(cx.listener(T::select_all))
        .on_action(cx.listener(T::copy))
        .on_action(cx.listener(T::cut))
        .on_action(cx.listener(T::paste_clipboard))
        .on_action(cx.listener(T::undo))
        .on_action(cx.listener(T::redo))
}

/// Extends the selection while the pointer drags. Call it while painting. These are
/// window listeners, so selecting continues with the pointer outside the field.
pub(super) fn track_selection<T: TextEditor>(editor: &Entity<T>, window: &mut Window) {
    let dragged = editor.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, _, window, cx| {
        dragged.update(cx, |editor, cx| {
            // A quick click is over before the listener of the release exists.
            if !event.dragging() {
                editor.buffer_mut().selecting = false;
            } else if editor.buffer().selecting {
                editor.go_to_point(event.position, true, window, cx);
            }
        });
    });
    let released = editor.clone();
    window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
        released.update(cx, |editor, _| editor.buffer_mut().selecting = false);
    });
}

/// Text and style of a field's content, with the composed text underlined.
pub(super) fn content(
    buffer: &TextBuffer,
    placeholder: &SharedString,
    placeholder_color: gpui::Hsla,
    style: &TextStyle,
) -> (SharedString, Vec<TextRun>) {
    let (text, color) = if buffer.value.is_empty() {
        (placeholder.clone(), placeholder_color)
    } else {
        (buffer.value.clone(), style.color)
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
    let marked = buffer.marked.clone().unwrap_or(0..0);
    let runs = [
        run(marked.start, false),
        run(marked.len(), true),
        run(text.len() - marked.end, false),
    ]
    .into_iter()
    .filter(|run| run.len > 0)
    .collect();
    (text, runs)
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}
