use std::ops::Range;

use gpui::{
    App, AvailableSpace, Bounds, ContentMask, Context, CursorStyle, Element, ElementId,
    ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    GlobalElementId, InspectorElementId, IntoElement, KeyBinding, LayoutId, LineLayout, PaintQuad,
    ParentElement, Pixels, Point, Rems, Render, Role, ScrollEvent, SharedString, Size, Style,
    Styled, TextAlign, TextRun, UTF16Selection, Window, WrappedLine, actions, div, fill, point,
    prelude::*, px, relative, size, transparent_black,
};

use super::{
    InputChange, focus,
    input::Submit,
    text_editor::{self, TextBuffer, TextEditor},
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text},
};

/// `RuxtuiInput` brings the keys that every text field has.
pub(super) const KEY_CONTEXT: &str = "RuxtuiInput RuxtuiTextarea";
const MIN_HEIGHT: Rems = gpui::rems(4.);
pub(super) const CARET_WIDTH: Pixels = px(1.5);
/// Width that stands for a selected line break, so that empty lines show it.
pub(super) const LINE_BREAK_WIDTH: Pixels = px(4.);

actions!(
    ruxtui_textarea,
    [
        Enter,
        NewLine,
        Up,
        Down,
        PageUp,
        PageDown,
        TextStart,
        TextEnd,
        SelectUp,
        SelectDown,
        SelectPageUp,
        SelectPageDown,
        SelectTextStart,
        SelectTextEnd,
    ]
);

/// Registers the keys that only the multi-line field has. They must come after the ones
/// of [`Input`](super::Input), to win over its Enter.
pub(super) fn bind_keys(cx: &mut App) {
    let context = Some("RuxtuiTextarea");
    cx.bind_keys([
        KeyBinding::new("enter", Enter, context),
        KeyBinding::new("shift-enter", NewLine, context),
        KeyBinding::new("up", Up, context),
        KeyBinding::new("down", Down, context),
        KeyBinding::new("pageup", PageUp, context),
        KeyBinding::new("pagedown", PageDown, context),
        KeyBinding::new("shift-up", SelectUp, context),
        KeyBinding::new("shift-down", SelectDown, context),
        KeyBinding::new("shift-pageup", SelectPageUp, context),
        KeyBinding::new("shift-pagedown", SelectPageDown, context),
    ]);
    if cx.platform_info().is_mac() {
        cx.bind_keys([
            KeyBinding::new("cmd-enter", Submit, context),
            KeyBinding::new("cmd-home", TextStart, context),
            KeyBinding::new("cmd-end", TextEnd, context),
            KeyBinding::new("cmd-shift-home", SelectTextStart, context),
            KeyBinding::new("cmd-shift-end", SelectTextEnd, context),
            KeyBinding::new("cmd-up", TextStart, context),
            KeyBinding::new("cmd-down", TextEnd, context),
            KeyBinding::new("cmd-shift-up", SelectTextStart, context),
            KeyBinding::new("cmd-shift-down", SelectTextEnd, context),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-enter", Submit, context),
            KeyBinding::new("ctrl-home", TextStart, context),
            KeyBinding::new("ctrl-end", TextEnd, context),
            KeyBinding::new("ctrl-shift-home", SelectTextStart, context),
            KeyBinding::new("ctrl-shift-end", SelectTextEnd, context),
        ]);
    }
}

/// Multi-line text field.
///
/// It wraps long lines and grows with its text. Like [`Input`](super::Input) it is a
/// view: create it once with `cx.new` and keep the [`Entity`]. It emits [`InputChange`],
/// with `Submit` for Ctrl+Enter, or Cmd+Enter on macOS. Tab moves to the next control.
///
/// ```
/// # use gpui::{App, AppContext, Entity};
/// # use ruxtui::Textarea;
/// # fn example(cx: &mut App) -> Entity<Textarea> {
/// cx.new(|cx| Textarea::new("Message", cx).placeholder("Type your message here."))
/// # }
/// ```
pub struct Textarea {
    focus: FocusHandle,
    pub(super) label: SharedString,
    text: TextBuffer,
    placeholder: SharedString,
    min_rows: Option<usize>,
    max_rows: Option<usize>,
    pub(super) disabled: bool,
    pub(super) invalid: bool,
    scroll: Pixels,
    /// Whether the next frame scrolls to the caret.
    reveal_caret: bool,
    /// Column that Up and Down return to after a shorter row.
    goal_x: Option<Pixels>,
    /// The place where a row wraps belongs to two rows. True puts the caret at the end
    /// of the first, false at the start of the second.
    at_row_end: bool,
    geometry: Option<Geometry>,
    /// Set in every frame by the [`PromptInput`](super::PromptInput) around the field:
    /// whether there is something to send.
    pub(super) prompt: Option<bool>,
    /// What `prompt` was in the last frame, for the keys.
    sends: Option<bool>,
}

/// Geometry of the last frame, to map pointer positions to text.
struct Geometry {
    typography: Typography,
    /// Where the text starts, with scrolling already applied.
    origin: Point<Pixels>,
    size: Size<Pixels>,
    max_scroll: Pixels,
}

impl EventEmitter<InputChange> for Textarea {}

impl Textarea {
    /// Creates an empty field. `label` is the name announced by screen readers; showing
    /// a visible label is up to the caller.
    pub fn new(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            label: label.into(),
            text: TextBuffer::default(),
            placeholder: SharedString::default(),
            min_rows: None,
            max_rows: None,
            disabled: false,
            invalid: false,
            scroll: px(0.),
            reveal_caret: true,
            goal_x: None,
            at_row_end: false,
            geometry: None,
            prompt: None,
            sends: None,
        }
    }

    /// Sets the text shown while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets the height of the empty field, in rows of text. Without it, the field is at
    /// least 64px tall.
    pub fn min_rows(mut self, rows: usize) -> Self {
        self.min_rows = Some(rows);
        self
    }

    /// Sets how many rows the field grows to before it scrolls. Without it, the field
    /// grows with its text.
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.max_rows = Some(rows);
        self
    }

    /// Sets the initial text.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.replace_value(&value.into());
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

    /// Current text. Lines end with `\n`.
    pub fn value(&self) -> &SharedString {
        &self.text.value
    }

    /// Replaces the text from code and clears the undo history. Does not emit
    /// [`InputChange::Change`].
    pub fn set_value(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.replace_value(&value.into());
        cx.notify();
    }

    /// Enables or disables an existing field.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        self.text.selecting = false;
        cx.notify();
    }

    /// Marks an existing field as invalid or valid.
    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        self.invalid = invalid;
        cx.notify();
    }

    /// The current text in rows, which may be newer than the last frame.
    fn rows(&self, window: &Window) -> Option<(&Geometry, Rows)> {
        let geometry = self.geometry.as_ref()?;
        let typography = &geometry.typography;
        let runs = typography.plain_run(self.text.value.len());
        let rows = typography.wrap(
            self.text.value.clone(),
            &runs,
            geometry.size.width - CARET_WIDTH,
            window,
        );
        Some((geometry, rows))
    }

    fn row_and_offset_at(&self, position: Point<Pixels>, window: &Window) -> Option<(Row, usize)> {
        let (geometry, rows) = self.rows(window)?;
        let position = position - geometry.origin;
        let row = rows.at_y(position.y);
        Some((rows.list[row].clone(), rows.offset_at(row, position.x)))
    }

    fn caret_row(&self, window: &Window) -> Option<Row> {
        let (_, rows) = self.rows(window)?;
        let row = rows.containing(self.text.cursor(), self.at_row_end);
        Some(rows.list[row].clone())
    }

    fn go_down(&mut self, count: isize, extend: bool, window: &Window, cx: &mut Context<Self>) {
        let Some((_, rows)) = self.rows(window) else {
            return;
        };
        let from = match (extend, count < 0) {
            (true, _) => self.text.cursor(),
            (false, true) => self.text.selection.start,
            (false, false) => self.text.selection.end,
        };
        let row = rows.containing(from, self.at_row_end);
        let x = self.goal_x.unwrap_or_else(|| rows.x_of(row, from));
        let target = row as isize + count;
        if target < 0 {
            self.go_to(0, extend, window, cx);
        } else if let Some(landing) = rows.list.get(target as usize) {
            let offset = rows.offset_at(target as usize, x);
            self.go_to(offset, extend, window, cx);
            self.goal_x = Some(x);
            self.at_row_end = landing.ends_at_wrap(offset);
        } else {
            self.go_to(self.text.value.len(), extend, window, cx);
        }
    }

    /// Rows that Page Up and Page Down move by: one less than fit, to keep some context.
    fn page(&self) -> isize {
        self.geometry.as_ref().map_or(1, |geometry| {
            let visible = geometry.size.height / geometry.typography.line_height;
            (visible as isize - 1).max(1)
        })
    }

    fn new_line(&mut self, _: &NewLine, window: &mut Window, cx: &mut Context<Self>) {
        self.insert(None, "\n", window, cx);
    }

    fn enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        if self.sends.is_some() {
            self.submit(&Submit, window, cx);
        } else {
            self.new_line(&NewLine, window, cx);
        }
    }

    fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        if self.sends != Some(false) {
            cx.emit(InputChange::Submit);
        }
    }

    fn up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        self.go_down(-1, false, window, cx);
    }

    fn down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        self.go_down(1, false, window, cx);
    }

    fn page_up(&mut self, _: &PageUp, window: &mut Window, cx: &mut Context<Self>) {
        self.go_down(-self.page(), false, window, cx);
    }

    fn page_down(&mut self, _: &PageDown, window: &mut Window, cx: &mut Context<Self>) {
        self.go_down(self.page(), false, window, cx);
    }

    fn text_start(&mut self, _: &TextStart, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(0, false, window, cx);
    }

    fn text_end(&mut self, _: &TextEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(self.text.value.len(), false, window, cx);
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        self.go_down(-1, true, window, cx);
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        self.go_down(1, true, window, cx);
    }

    fn select_page_up(&mut self, _: &SelectPageUp, window: &mut Window, cx: &mut Context<Self>) {
        self.go_down(-self.page(), true, window, cx);
    }

    fn select_page_down(
        &mut self,
        _: &SelectPageDown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_down(self.page(), true, window, cx);
    }

    fn select_text_start(
        &mut self,
        _: &SelectTextStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_to(0, true, window, cx);
    }

    fn select_text_end(&mut self, _: &SelectTextEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(self.text.value.len(), true, window, cx);
    }

    /// Scrolls the text. At either end the page around the field scrolls instead.
    fn on_scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(geometry) = &self.geometry else {
            return;
        };
        let delta = event.delta.pixel_delta(geometry.typography.line_height).y;
        let scroll = (self.scroll - delta).clamp(px(0.), geometry.max_scroll);
        if scroll != self.scroll {
            self.scroll = scroll;
            cx.stop_propagation();
            cx.notify();
        }
    }
}

impl TextEditor for Textarea {
    fn buffer(&self) -> &TextBuffer {
        &self.text
    }

    fn buffer_mut(&mut self) -> &mut TextBuffer {
        &mut self.text
    }

    fn clean(text: &str) -> String {
        text.replace("\r\n", "\n").replace('\r', "\n")
    }

    fn offset_at(&self, position: Point<Pixels>, window: &Window) -> usize {
        self.row_and_offset_at(position, window)
            .map_or(0, |(_, offset)| offset)
    }

    fn paragraph_at(&self, offset: usize) -> Range<usize> {
        let value = &self.text.value;
        let start = value[..offset].rfind('\n').map_or(0, |index| index + 1);
        let end = value[offset..]
            .find('\n')
            .map_or(value.len(), |index| offset + index);
        start..end
    }

    fn caret_moved(&mut self) {
        self.reveal_caret = true;
        self.goal_x = None;
        self.at_row_end = false;
    }

    fn go_to_line_start(&mut self, extend: bool, window: &Window, cx: &mut Context<Self>) {
        if let Some(row) = self.caret_row(window) {
            self.go_to(row.range.start, extend, window, cx);
        }
    }

    fn go_to_line_end(&mut self, extend: bool, window: &Window, cx: &mut Context<Self>) {
        if let Some(row) = self.caret_row(window) {
            self.go_to(row.range.end, extend, window, cx);
            self.at_row_end = row.wraps;
        }
    }

    fn go_to_point(
        &mut self,
        position: Point<Pixels>,
        extend: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((row, offset)) = self.row_and_offset_at(position, window) {
            self.go_to(offset, extend, window, cx);
            self.at_row_end = row.ends_at_wrap(offset);
        }
    }
}

impl EntityInputHandler for Textarea {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        Some(self.text.text_for_range(range, adjusted_range))
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(self.text.utf16_selection())
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.text.range_from_utf16(&range);
        self.select(range.start, range.end, window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.utf16_len())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.text.utf16_marked()
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_composing(window, cx);
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.insert(range, text, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.compose(range, new_text, new_selected_range, window, cx);
    }

    /// The part of the range in its first row, where the IME opens its window.
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.text.range_from_utf16(&range);
        let (geometry, rows) = self.rows(window)?;
        let row = rows.containing(range.start, false);
        let end = range.end.min(rows.list[row].range.end);
        let top = rows.top_of(row);
        Some(Bounds::from_corners(
            geometry.origin + point(rows.x_of(row, range.start), top),
            geometry.origin + point(rows.x_of(row, end), top + rows.line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.text.offset_to_utf16(self.offset_at(point, window)))
    }
}

impl Focusable for Textarea {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Textarea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sends = self.prompt.take();
        let in_prompt = self.sends.is_some();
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
            .id(("ruxtui-textarea", cx.entity_id()))
            .role(Role::MultilineTextInput)
            .aria_label(self.label.clone())
            .aria_value(self.text.value.clone())
            .aria_placeholder(self.placeholder.clone())
            .w_full()
            .when(self.min_rows.is_none(), |this| this.min_h(MIN_HEIGHT))
            .px(ControlSize::PADDING)
            .py(space::SM)
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(fill)
            .text_color(colors.foreground)
            .text_token(text::BASE)
            .on_scroll(cx.listener(Self::on_scroll))
            .when_some(ring.filter(|_| !in_prompt), |this, color| {
                this.child(focus::ring(color, radius))
            })
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                focus::track(text_editor::with_editing(this, cx), &self.focus, cx)
                    .key_context(KEY_CONTEXT)
                    .cursor(CursorStyle::IBeam)
                    .on_action(cx.listener(Self::enter))
                    .on_action(cx.listener(Self::new_line))
                    .on_action(cx.listener(Self::submit))
                    .on_action(cx.listener(Self::up))
                    .on_action(cx.listener(Self::down))
                    .on_action(cx.listener(Self::page_up))
                    .on_action(cx.listener(Self::page_down))
                    .on_action(cx.listener(Self::text_start))
                    .on_action(cx.listener(Self::text_end))
                    .on_action(cx.listener(Self::select_up))
                    .on_action(cx.listener(Self::select_down))
                    .on_action(cx.listener(Self::select_page_up))
                    .on_action(cx.listener(Self::select_page_down))
                    .on_action(cx.listener(Self::select_text_start))
                    .on_action(cx.listener(Self::select_text_end))
            })
            .when(in_prompt, |this| {
                this.border_0().bg(transparent_black()).opacity(1.)
            })
            .child(TextareaText {
                textarea: cx.entity(),
            })
    }
}

/// What the shape of the text depends on, besides the text and the width.
#[derive(Clone)]
struct Typography {
    run: TextRun,
    font_size: Pixels,
    line_height: Pixels,
}

impl Typography {
    fn plain_run(&self, len: usize) -> [TextRun; 1] {
        [TextRun {
            len,
            ..self.run.clone()
        }]
    }

    fn wrap(&self, text: SharedString, runs: &[TextRun], width: Pixels, window: &Window) -> Rows {
        // An error here has no known cause; the field then shows no text.
        let lines = window
            .text_system()
            .shape_text(text, self.font_size, runs, Some(width.max(px(1.))), None)
            .unwrap_or_default();
        Rows::new(lines, self.line_height)
    }
}

pub(super) fn closest_index(line: &LineLayout, x: Pixels) -> usize {
    let index = line.closest_index_for_x(x);
    // GPUI takes any point inside the last letter as the end of the line.
    let glyphs = line.runs.iter().flat_map(|run| run.glyphs.iter());
    match glyphs.map(|glyph| glyph.index).max() {
        Some(last) if index == line.len && x < (line.x_for_index(last) + line.width) / 2. => last,
        _ => index,
    }
}

/// One line on screen.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    /// Index of the line of text that it belongs to.
    line: usize,
    line_start: usize,
    range: Range<usize>,
    /// Whether the line continues in the next row.
    wraps: bool,
}

impl Row {
    fn ends_at_wrap(&self, offset: usize) -> bool {
        self.wraps && offset == self.range.end
    }
}

/// Wrapped text. There is always at least one row.
struct Rows {
    lines: Vec<WrappedLine>,
    list: Vec<Row>,
    line_height: Pixels,
}

impl Rows {
    fn new(lines: impl IntoIterator<Item = WrappedLine>, line_height: Pixels) -> Self {
        let mut lines: Vec<_> = lines.into_iter().collect();
        if lines.is_empty() {
            lines.push(WrappedLine::default());
        }
        let mut list = Vec::new();
        let mut line_start = 0;
        for (line, layout) in lines.iter().enumerate() {
            let mut start = line_start;
            for boundary in layout.wrap_boundaries() {
                let glyph = &layout.runs()[boundary.run_ix].glyphs[boundary.glyph_ix];
                // Glyphs of right-to-left text come in reverse order.
                let end = (line_start + glyph.index).max(start);
                list.push(Row {
                    line,
                    line_start,
                    range: start..end,
                    wraps: true,
                });
                start = end;
            }
            let end = line_start + layout.len();
            list.push(Row {
                line,
                line_start,
                range: start..end,
                wraps: false,
            });
            line_start = end + 1;
        }
        Self {
            lines,
            list,
            line_height,
        }
    }

    fn height(&self) -> Pixels {
        self.top_of(self.list.len())
    }

    fn top_of(&self, row: usize) -> Pixels {
        self.line_height * row as f32
    }

    fn at_y(&self, y: Pixels) -> usize {
        ((y / self.line_height).max(0.) as usize).min(self.list.len() - 1)
    }

    fn containing(&self, offset: usize, at_row_end: bool) -> usize {
        let row = self
            .list
            .partition_point(|row| row.range.start <= offset)
            .saturating_sub(1);
        match row.checked_sub(1) {
            Some(previous) if at_row_end && self.list[previous].ends_at_wrap(offset) => previous,
            _ => row,
        }
    }

    fn x_of(&self, row: usize, offset: usize) -> Pixels {
        let row = &self.list[row];
        let line = &self.lines[row.line].unwrapped_layout;
        line.x_for_index(offset - row.line_start)
            - line.x_for_index(row.range.start - row.line_start)
    }

    fn offset_at(&self, row: usize, x: Pixels) -> usize {
        let row = &self.list[row];
        let line = &self.lines[row.line].unwrapped_layout;
        let x = line.x_for_index(row.range.start - row.line_start) + x;
        let index = closest_index(line, x);
        (row.line_start + index).clamp(row.range.start, row.range.end)
    }

    /// Left and right edges of the selection in a row.
    fn selected(&self, row: usize, selection: &Range<usize>) -> Option<(Pixels, Pixels)> {
        let Row { range, wraps, .. } = &self.list[row];
        let start = selection.start.max(range.start);
        let end = selection.end.min(range.end);
        let has_break = !wraps && start <= range.end && selection.end > range.end;
        if start >= end && !has_break {
            return None;
        }
        let break_width = if has_break { LINE_BREAK_WIDTH } else { px(0.) };
        Some((self.x_of(row, start), self.x_of(row, end) + break_width))
    }
}

/// Paints text, selection and caret, with vertical scrolling.
struct TextareaText {
    textarea: Entity<Textarea>,
}

struct Content {
    typography: Typography,
    text: SharedString,
    runs: Vec<TextRun>,
}

struct TextareaTextPrepaint {
    rows: Rows,
    origin: Point<Pixels>,
    selection: Vec<PaintQuad>,
    caret: PaintQuad,
}

impl Element for TextareaText {
    type RequestLayoutState = Content;
    type PrepaintState = TextareaTextPrepaint;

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
    ) -> (LayoutId, Content) {
        let placeholder_color = cx.theme().colors.muted_foreground;
        let textarea = self.textarea.read(cx);
        let style = window.text_style();
        let typography = Typography {
            run: style.to_run(0),
            font_size: style.font_size.to_pixels(window.rem_size()),
            line_height: window.line_height(),
        };
        let (text, runs) = text_editor::content(
            &textarea.text,
            &textarea.placeholder,
            placeholder_color,
            &style,
        );
        let min_rows = textarea.min_rows.unwrap_or(1).max(1);
        let max_rows = textarea.max_rows.unwrap_or(usize::MAX).max(min_rows);

        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let measured = (typography.clone(), text.clone(), runs.clone());
        let layout = window.request_measured_layout(style, move |known, available, window, _| {
            let (typography, text, runs) = &measured;
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width,
                AvailableSpace::MinContent | AvailableSpace::MaxContent => px(0.),
            });
            let rows = typography.wrap(text.clone(), runs, width - CARET_WIDTH, window);
            let visible = rows.list.len().clamp(min_rows, max_rows);
            size(width, rows.top_of(visible))
        });
        let content = Content {
            typography,
            text,
            runs,
        };
        (layout, content)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        content: &mut Content,
        window: &mut Window,
        cx: &mut App,
    ) -> TextareaTextPrepaint {
        let colors = &cx.theme().colors;
        let (caret_color, selection_color) = (colors.foreground, colors.primary.opacity(0.2));
        let line_height = content.typography.line_height;
        let text_width = bounds.size.width - CARET_WIDTH;
        let rows = content
            .typography
            .wrap(content.text.clone(), &content.runs, text_width, window);

        let textarea = self.textarea.read(cx);
        let focused = textarea.focus.is_focused(window);
        let cursor = textarea.text.cursor();
        let caret_row = rows.containing(cursor, textarea.at_row_end);
        let caret_top = rows.top_of(caret_row);
        let max_scroll = (rows.height() - bounds.size.height).max(px(0.));
        let mut scroll = textarea.scroll;
        if focused && textarea.reveal_caret {
            scroll = scroll
                .max(caret_top + line_height - bounds.size.height)
                .min(caret_top);
        }
        let scroll = scroll.clamp(px(0.), max_scroll);
        let origin = bounds.origin - point(px(0.), scroll);

        let selection = (0..rows.list.len())
            .filter_map(|row| {
                let (left, right) = rows.selected(row, &textarea.text.selection)?;
                let top = rows.top_of(row);
                let area = Bounds::from_corners(
                    origin + point(left, top),
                    origin + point(right, top + line_height),
                );
                area.intersects(&bounds)
                    .then(|| fill(area, selection_color))
            })
            .collect();
        let caret_x = rows.x_of(caret_row, cursor);
        let inset = line_height * 0.1;
        let caret = fill(
            Bounds::new(
                origin + point(caret_x, caret_top + inset),
                size(CARET_WIDTH, line_height - inset * 2.),
            ),
            caret_color,
        );

        let geometry = Geometry {
            typography: content.typography.clone(),
            origin,
            size: bounds.size,
            max_scroll,
        };
        self.textarea.update(cx, |textarea, _| {
            textarea.scroll = scroll;
            // Coming back with Tab shows the caret again.
            textarea.reveal_caret = !focused;
            textarea.geometry = Some(geometry);
        });

        TextareaTextPrepaint {
            rows,
            origin,
            selection,
            caret,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Content,
        prepaint: &mut TextareaTextPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let textarea = self.textarea.read(cx);
        let focus = textarea.focus.clone();
        let focused = !textarea.disabled && focus.is_focused(window);
        let has_selection = !textarea.text.selection.is_empty();
        let selecting = textarea.text.selecting;

        if !textarea.disabled {
            window.handle_input(
                &focus,
                ElementInputHandler::new(bounds, self.textarea.clone()),
                cx,
            );
        }

        let TextareaTextPrepaint {
            rows,
            origin,
            selection,
            caret,
        } = prepaint;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if focused {
                for area in selection.drain(..) {
                    window.paint_quad(area);
                }
            }
            for (index, row) in rows.list.iter().enumerate() {
                let continues = index > 0 && rows.list[index - 1].line == row.line;
                if continues {
                    continue;
                }
                let line = &rows.lines[row.line];
                let line_origin = *origin + point(px(0.), rows.top_of(index));
                let area = Bounds::new(line_origin, line.size(rows.line_height));
                if area.top() < bounds.bottom() && area.bottom() > bounds.top() {
                    // A failure here is glyph rasterization; the next frame tries again.
                    let _ = line.paint(
                        line_origin,
                        rows.line_height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
            }
            if focused && !has_selection {
                window.paint_quad(caret.clone());
            }
        });

        if selecting {
            text_editor::track_selection(&self.textarea, window);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{
        Modifiers, MouseButton, MouseDownEvent, ScrollDelta, TestAppContext, VisualTestContext,
    };

    use super::*;
    use crate::{
        Input,
        components::testing::{click, draw, measure},
    };

    /// Eleven letters fit in a row.
    const WIDTH: f32 = 120.;
    const LETTER: f32 = 8.4;
    const ROW: f32 = 20.;

    fn open(
        cx: &mut TestAppContext,
        build: impl FnOnce(Textarea) -> Textarea,
    ) -> (Entity<Textarea>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let textarea = cx.new(|cx| build(Textarea::new("Message", cx)));
        let view = textarea.clone();
        let cx = draw(cx, move || div().w(px(WIDTH)).child(view.clone()));
        cx.update(|window, cx| window.focus(&textarea.focus_handle(cx), cx));
        cx.run_until_parked();
        (textarea, cx)
    }

    fn open_text<'a>(
        cx: &'a mut TestAppContext,
        text: &'static str,
    ) -> (Entity<Textarea>, &'a mut VisualTestContext) {
        open(cx, |textarea| textarea.default_value(text))
    }

    fn value(textarea: &Entity<Textarea>, cx: &mut VisualTestContext) -> String {
        textarea.read_with(cx, |textarea, _| textarea.value().to_string())
    }

    fn selection(textarea: &Entity<Textarea>, cx: &mut VisualTestContext) -> Range<usize> {
        textarea.read_with(cx, |textarea, _| textarea.text.selection.clone())
    }

    fn scroll(textarea: &Entity<Textarea>, cx: &mut VisualTestContext) -> f32 {
        textarea.read_with(cx, |textarea, _| textarea.scroll.into())
    }

    /// Presses the keys and returns the selection after each one.
    fn after_keys(
        textarea: &Entity<Textarea>,
        cx: &mut VisualTestContext,
        keys: &str,
    ) -> Vec<Range<usize>> {
        keys.split(' ')
            .map(|key| {
                cx.simulate_keystrokes(key);
                selection(textarea, cx)
            })
            .collect()
    }

    /// Point over a letter, just after its left edge.
    fn at(row: usize, column: usize) -> Point<Pixels> {
        point(
            px(11. + column as f32 * LETTER + 1.),
            px(9. + (row as f32 + 0.5) * ROW),
        )
    }

    fn click_times(cx: &mut VisualTestContext, position: Point<Pixels>, click_count: usize) {
        cx.simulate_event(MouseDownEvent {
            position,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count,
            first_mouse: false,
        });
    }

    fn wheel(cx: &mut VisualTestContext, rows: f32) {
        cx.simulate_event(ScrollEvent {
            position: at(0, 0),
            delta: ScrollDelta::Lines(point(0., rows)),
            ..Default::default()
        });
    }

    #[gpui::test]
    fn grows_with_its_text_between_the_limits(cx: &mut TestAppContext) {
        let around_the_rows = 18.;
        let height = |cx: &mut TestAppContext, build: fn(Textarea) -> Textarea| {
            let (_, cx) = open(cx, build);
            measure(cx).1
        };
        assert_eq!(height(cx, |textarea| textarea), 64.);
        assert_eq!(
            height(cx, |textarea| textarea.min_rows(1)),
            ROW + around_the_rows
        );
        assert_eq!(
            height(cx, |textarea| textarea.min_rows(4)),
            4. * ROW + around_the_rows
        );
        assert_eq!(
            height(cx, |textarea| textarea.default_value("1\n2\n3\n4\n5")),
            5. * ROW + around_the_rows
        );
        assert_eq!(
            height(cx, |textarea| textarea
                .default_value("1\n2\n3\n4\n5")
                .max_rows(3)),
            3. * ROW + around_the_rows
        );
        assert_eq!(
            height(cx, |textarea| textarea
                .placeholder("a long placeholder that wraps")
                .min_rows(1)),
            3. * ROW + around_the_rows
        );
    }

    #[gpui::test]
    fn grows_while_typing_past_the_end_of_a_row(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, |textarea| textarea.min_rows(1));
        cx.simulate_input("hello world");
        assert_eq!(measure(cx).1, 38.);
        cx.simulate_input(" again");
        assert_eq!(measure(cx).1, 58.);
    }

    #[gpui::test]
    fn enter_adds_a_line(cx: &mut TestAppContext) {
        let (textarea, cx) = open(cx, |textarea| textarea);
        cx.simulate_keystrokes("a enter b shift-enter c");
        assert_eq!(value(&textarea, cx), "a\nb\nc");
    }

    #[gpui::test]
    fn tab_moves_to_the_next_control(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let textarea = cx.new(|cx| Textarea::new("Message", cx));
        let next = cx.new(|cx| Input::new("Next", cx));
        let children = (textarea.clone(), next.clone());
        let cx = draw(cx, move || {
            div()
                .w(px(WIDTH))
                .child(children.0.clone())
                .child(children.1.clone())
        });
        cx.simulate_keystrokes("tab a tab b");
        assert_eq!(value(&textarea, cx), "a");
        assert_eq!(next.read_with(cx, |next, _| next.value().clone()), "b");
    }

    #[gpui::test]
    fn reports_changes_and_submits_with_the_modifier(cx: &mut TestAppContext) {
        let (textarea, cx) = open(cx, |textarea| textarea);
        let events = Rc::new(RefCell::new(Vec::new()));
        let log = events.clone();
        cx.update(|_, cx| {
            cx.subscribe(&textarea, move |_, event: &InputChange, _| {
                log.borrow_mut().push(event.clone());
            })
            .detach();
        });
        cx.simulate_keystrokes("a enter secondary-enter");
        assert_eq!(
            *events.borrow(),
            [
                InputChange::Change("a".into()),
                InputChange::Change("a\n".into()),
                InputChange::Submit,
            ]
        );
    }

    #[gpui::test]
    fn up_and_down_keep_the_column(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "abcdef\nab\nabcdefg");
        cx.simulate_keystrokes("left");
        assert_eq!(
            after_keys(&textarea, cx, "up up down down"),
            [9..9, 6..6, 9..9, 16..16]
        );
        assert_eq!(
            after_keys(&textarea, cx, "up left up"),
            [9..9, 8..8, 1..1],
            "moving sideways picks another column"
        );
    }

    #[gpui::test]
    fn up_and_down_end_at_the_edges_of_the_text(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "abc\ndef");
        assert_eq!(
            after_keys(&textarea, cx, "left up up down down"),
            [6..6, 2..2, 0..0, 4..4, 7..7]
        );
        assert_eq!(
            after_keys(&textarea, cx, "left shift-up shift-up up"),
            [6..6, 2..6, 0..6, 0..0]
        );
        assert_eq!(
            after_keys(&textarea, cx, "right shift-down down"),
            [1..1, 1..5, 7..7]
        );
    }

    #[gpui::test]
    fn home_and_end_stay_in_the_wrapped_row(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "hello world again");
        assert_eq!(
            after_keys(&textarea, cx, "home end left home"),
            [6..6, 17..17, 16..16, 6..6]
        );
        assert_eq!(
            after_keys(&textarea, cx, "left home end end home"),
            [5..5, 0..0, 6..6, 6..6, 0..0],
            "the end of the first row is not the start of the second"
        );
        assert_eq!(
            after_keys(&textarea, cx, "shift-end down up home"),
            [0..6, 12..12, 6..6, 0..0]
        );
        assert_eq!(after_keys(&textarea, cx, "end shift-home"), [6..6, 0..6]);
    }

    #[gpui::test]
    fn reaches_the_edges_of_the_text(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "ab\ncd");
        assert_eq!(
            after_keys(
                &textarea,
                cx,
                "secondary-home secondary-shift-end secondary-end secondary-shift-home"
            ),
            [0..0, 0..5, 5..5, 0..5]
        );
    }

    #[gpui::test]
    fn takes_the_keys_of_a_mac_in_the_browser(cx: &mut TestAppContext) {
        cx.set_platform_info(gpui::PlatformInfo {
            os: gpui::OperatingSystem::Mac,
            target: gpui::PlatformTarget::Web,
        });
        let (textarea, cx) = open_text(cx, "ab\ncd");
        assert_eq!(
            after_keys(&textarea, cx, "cmd-up cmd-shift-down"),
            [0..0, 0..5]
        );
    }

    #[gpui::test]
    fn words_continue_on_the_next_line(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "one\ntwo");
        let word_left = if cx.update(|_, cx| cx.platform_info().is_mac()) {
            "alt-left"
        } else {
            "ctrl-left"
        };
        assert_eq!(
            after_keys(&textarea, cx, &format!("{word_left} {word_left}")),
            [4..4, 0..0]
        );
        cx.simulate_keystrokes("end delete");
        assert_eq!(value(&textarea, cx), "onetwo");
    }

    #[gpui::test]
    fn page_keys_move_by_the_rows_that_fit(cx: &mut TestAppContext) {
        let (textarea, cx) = open(cx, |textarea| {
            textarea.default_value("0\n1\n2\n3\n4\n5\n6").max_rows(3)
        });
        assert_eq!(scroll(&textarea, cx), 4. * ROW);
        assert_eq!(
            after_keys(&textarea, cx, "pageup pageup shift-pageup pagedown"),
            [9..9, 5..5, 1..5, 9..9]
        );
        assert_eq!(scroll(&textarea, cx), 2. * ROW);
        assert_eq!(
            after_keys(&textarea, cx, "shift-pagedown pagedown"),
            [9..13, 13..13]
        );
    }

    #[gpui::test]
    fn scrolls_only_as_much_as_the_caret_needs(cx: &mut TestAppContext) {
        let (textarea, cx) = open(cx, |textarea| {
            textarea.default_value("0\n1\n2\n3\n4").max_rows(3)
        });
        assert_eq!(scroll(&textarea, cx), 2. * ROW);
        cx.simulate_keystrokes("up up");
        assert_eq!(scroll(&textarea, cx), 2. * ROW);
        cx.simulate_keystrokes("up");
        assert_eq!(scroll(&textarea, cx), ROW);
        textarea.update(cx, |textarea, cx| textarea.set_value("short", cx));
        cx.run_until_parked();
        assert_eq!(scroll(&textarea, cx), 0.);
    }

    #[gpui::test]
    fn starts_at_the_top_until_it_has_focus(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let textarea = cx.new(|cx| {
            Textarea::new("Message", cx)
                .default_value("0\n1\n2\n3\n4")
                .max_rows(3)
        });
        let view = textarea.clone();
        let cx = draw(cx, move || div().w(px(WIDTH)).child(view.clone()));
        assert_eq!(scroll(&textarea, cx), 0.);
        cx.simulate_keystrokes("tab");
        assert_eq!(scroll(&textarea, cx), 2. * ROW);
    }

    #[gpui::test]
    fn the_wheel_scrolls_until_the_next_key(cx: &mut TestAppContext) {
        let (textarea, cx) = open(cx, |textarea| {
            textarea.default_value("0\n1\n2\n3\n4\n5").max_rows(3)
        });
        wheel(cx, 1.);
        assert_eq!(scroll(&textarea, cx), 2. * ROW);
        wheel(cx, 50.);
        wheel(cx, 50.);
        assert_eq!(scroll(&textarea, cx), 0.);
        cx.simulate_input("x");
        assert_eq!(scroll(&textarea, cx), 3. * ROW);
    }

    #[gpui::test]
    fn dragging_selects_across_lines(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "abc\ndef\nghi");
        let none = Modifiers::default();
        cx.simulate_mouse_down(at(0, 1), MouseButton::Left, none);
        cx.simulate_mouse_move(at(1, 2), MouseButton::Left, none);
        assert_eq!(selection(&textarea, cx), 1..6);
        cx.simulate_mouse_move(point(px(900.), px(900.)), MouseButton::Left, none);
        cx.simulate_mouse_up(point(px(900.), px(900.)), MouseButton::Left, none);
        assert_eq!(selection(&textarea, cx), 1..11);
        cx.simulate_mouse_move(at(0, 0), None, none);
        assert_eq!(selection(&textarea, cx), 1..11);
    }

    #[gpui::test]
    fn click_count_selects_word_then_line(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "one\nhello world again\ntwo");
        click_times(cx, at(1, 7), 2);
        assert_eq!(selection(&textarea, cx), 10..15);
        click_times(cx, at(2, 1), 3);
        assert_eq!(selection(&textarea, cx), 4..21);
        click_times(cx, at(0, 9), 2);
        assert_eq!(selection(&textarea, cx), 3..3);
    }

    #[gpui::test]
    fn a_click_after_a_wrapped_row_stays_in_it(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "hello world again");
        cx.simulate_click(point(px(WIDTH - 2.), px(19.)), Modifiers::default());
        assert_eq!(selection(&textarea, cx), 6..6);
        cx.simulate_keystrokes("home");
        assert_eq!(selection(&textarea, cx), 0..0);
    }

    #[gpui::test]
    fn a_click_under_the_text_focuses_it(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "one");
        cx.update(|window, cx| window.blur(cx));
        cx.simulate_click(point(px(60.), px(60.)), Modifiers::default());
        cx.simulate_input("!");
        assert_eq!(value(&textarea, cx), "one!");
    }

    #[gpui::test]
    fn selected_line_breaks_are_visible(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "ab\n\ncd");
        let edges = cx.update(|window, cx| {
            let textarea = textarea.read(cx);
            let (_, rows) = textarea.rows(window).unwrap();
            [0, 1, 2].map(|row| rows.selected(row, &(1..4)))
        });
        let line_break = LINE_BREAK_WIDTH;
        assert_eq!(edges[0], Some((px(LETTER), px(2. * LETTER) + line_break)));
        assert_eq!(edges[1], Some((px(0.), line_break)));
        assert_eq!(edges[2], None);
    }

    #[gpui::test]
    fn pasted_lines_are_kept(cx: &mut TestAppContext) {
        let (textarea, cx) = open(cx, |textarea| textarea);
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("a\r\nb\rc".into()));
        cx.simulate_keystrokes("secondary-v");
        assert_eq!(value(&textarea, cx), "a\nb\nc");

        cx.simulate_keystrokes("secondary-a secondary-x");
        assert_eq!(value(&textarea, cx), "");
        let clipboard = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(clipboard.as_deref(), Some("a\nb\nc"));
    }

    #[gpui::test]
    fn undo_works_across_lines(cx: &mut TestAppContext) {
        let (textarea, cx) = open(cx, |textarea| textarea);
        cx.simulate_keystrokes("a enter b secondary-z");
        assert_eq!(value(&textarea, cx), "a\n");
        cx.simulate_keystrokes("secondary-shift-z");
        assert_eq!(value(&textarea, cx), "a\nb");
    }

    #[gpui::test]
    fn input_method_composes_and_finds_its_place(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "é👍\n");
        cx.update(|window, cx| {
            textarea.update(cx, |textarea, cx| {
                textarea.replace_and_mark_text_in_range(None, "ni", Some(1..1), window, cx);
                assert_eq!(textarea.marked_text_range(window, cx), Some(4..6));
                let selected = textarea.selected_text_range(false, window, cx).unwrap();
                assert_eq!(selected.range, 5..5);
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            textarea.update(cx, |textarea, cx| {
                let unused = Bounds::default();
                let bounds = textarea.bounds_for_range(4..6, unused, window, cx).unwrap();
                assert_eq!(bounds.origin, point(px(11.), px(9. + ROW)));
                assert_eq!(bounds.size, size(px(2. * LETTER), px(ROW)));

                textarea.replace_text_in_range(None, "你", window, cx);
                assert_eq!(textarea.value(), "é👍\n你");
                assert_eq!(textarea.text_length_utf16(window, cx), Some(5));

                textarea.set_selected_text_range(1..3, window, cx);
                let mut adjusted = None;
                let text = textarea.text_for_range(1..3, &mut adjusted, window, cx);
                assert_eq!(text.as_deref(), Some("👍"));
                assert_eq!(adjusted, Some(1..3));

                let index = textarea.character_index_for_point(at(1, 0), window, cx);
                assert_eq!(index, Some(4));

                textarea.replace_and_mark_text_in_range(None, "x", None, window, cx);
                textarea.unmark_text(window, cx);
                assert_eq!(textarea.marked_text_range(window, cx), None);
                assert_eq!(textarea.value(), "éx\n你");
            });
        });
    }

    #[gpui::test]
    fn several_keys_in_one_frame_use_the_newest_text(cx: &mut TestAppContext) {
        let (textarea, cx) = open_text(cx, "ab");
        cx.update(|window, cx| {
            textarea.update(cx, |textarea, cx| {
                textarea.set_value("é\né", cx);
                textarea.up(&Up, window, cx);
                assert_eq!(textarea.text.cursor(), 2);
            });
        });
    }

    #[gpui::test]
    fn does_nothing_before_the_first_frame(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let textarea = cx.new(|cx| Textarea::new("Message", cx).default_value("a\nb"));
        let cx = draw(cx, || div());
        cx.update(|window, cx| {
            textarea.update(cx, |textarea, cx| {
                textarea.up(&Up, window, cx);
                textarea.page_up(&PageUp, window, cx);
                textarea.on_scroll(&ScrollEvent::default(), window, cx);
                assert_eq!(textarea.offset_at(point(px(0.), px(0.)), window), 0);
                assert_eq!(textarea.text.cursor(), 3);
            });
        });
    }

    #[gpui::test]
    fn takes_no_edits_while_disabled(cx: &mut TestAppContext) {
        let (textarea, cx) = open(cx, |textarea| textarea.invalid(true).disabled(true));
        click(cx, "subject");
        cx.simulate_input("a");
        assert_eq!(value(&textarea, cx), "");

        cx.update(|_, cx| crate::Theme::dark().apply(cx));
        textarea.update(cx, |textarea, cx| {
            textarea.set_disabled(false, cx);
            textarea.set_invalid(false, cx);
        });
        cx.run_until_parked();
        click(cx, "subject");
        cx.simulate_input("a");
        assert_eq!(value(&textarea, cx), "a");
    }
}
