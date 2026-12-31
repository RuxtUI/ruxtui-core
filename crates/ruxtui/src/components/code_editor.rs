mod element;
mod lines;

use std::{ops::Range, rc::Rc};

use gpui::{
    App, Bounds, Context, CursorStyle, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    HighlightStyle, KeyBinding, KeyDownEvent, Pixels, Point, Render, Role, ScrollHandle,
    ShapedLine, SharedString, Styled, TextRun, UTF16Selection, Window, actions, combine_highlights,
    div, point, prelude::*,
};

use self::{
    element::EditorText,
    lines::{Edit, Indent},
};
use super::{
    InputChange,
    code_block::usable,
    focus,
    input::Submit,
    scroll_area::{ScrollAxes, Scrolling, viewport},
    text_editor::{self, TextBuffer, TextEditor},
    textarea::{
        self, Down, Enter, NewLine, PageDown, PageUp, SelectDown, SelectPageDown, SelectPageUp,
        SelectTextEnd, SelectTextStart, SelectUp, TextEnd, TextStart, Up,
    },
    typography::monospace,
};
use crate::{
    ActiveTheme, Theme,
    tokens::{TextToken as _, text},
};

actions!(
    ruxtui_code_editor,
    [IndentLines, OutdentLines, MoveUp, MoveDown, ToggleComment]
);

/// Registers the keys that only the editor has. The others are the ones of
/// [`Textarea`](super::Textarea).
pub(super) fn bind_keys(cx: &mut App) {
    let context = Some("RuxtuiCodeEditor");
    let comment = if cx.platform_info().is_mac() {
        "cmd-/"
    } else {
        "ctrl-/"
    };
    cx.bind_keys([
        KeyBinding::new("tab", IndentLines, context),
        KeyBinding::new("shift-tab", OutdentLines, context),
        KeyBinding::new("alt-up", MoveUp, context),
        KeyBinding::new("alt-down", MoveDown, context),
        KeyBinding::new(comment, ToggleComment, context),
    ]);
}

type Highlights = Vec<(Range<usize>, HighlightStyle)>;
type Highlighter = Rc<dyn Fn(&str, &App) -> Highlights>;

/// Field to write code, with line numbers and the colors of any highlighter.
///
/// It only draws the lines on screen. Long lines scroll to the side. The library does not
/// know any language: to color the code, pass a function to
/// [`highlighter`](Self::highlighter).
///
/// Tab indents, so to leave the editor with the keyboard, press Escape and then Tab.
/// Enter keeps the indentation. Alt+Up and Alt+Down move lines.
///
/// Like [`Textarea`](super::Textarea) it is a view: create it once with `cx.new` and keep
/// the [`Entity`](gpui::Entity). It emits [`InputChange`]. It fills its container, which
/// needs a height.
///
/// ```
/// # use gpui::{App, AppContext, Entity};
/// # use ruxtui::CodeEditor;
/// # fn example(cx: &mut App) -> Entity<CodeEditor> {
/// cx.new(|cx| {
///     CodeEditor::new("main.rs", cx)
///         .default_value("fn main() {\n    println!(\"Hello\");\n}\n")
///         .line_comment("//")
/// })
/// # }
/// ```
pub struct CodeEditor {
    focus: FocusHandle,
    label: SharedString,
    text: TextBuffer,
    indent: Indent,
    comment: SharedString,
    line_numbers: bool,
    read_only: bool,
    highlighter: Option<Highlighter>,
    marks: Highlights,
    scroll: ScrollHandle,
    /// Whether the next frame scrolls to the caret.
    reveal_caret: bool,
    /// Column that Up and Down return to after a shorter line.
    goal_x: Option<Pixels>,
    /// Whether Tab goes to the next control, after Escape.
    tab_leaves: bool,
    painted: Option<Painted>,
    document: Option<Document>,
}

/// Geometry of the last frame, to map pointer positions to text.
struct Painted {
    run: TextRun,
    font_size: Pixels,
    line_height: Pixels,
    /// Where the text starts, with scrolling already applied.
    origin: Point<Pixels>,
}

/// What is worth keeping from one frame to the next, while the text is the same.
struct Document {
    value: SharedString,
    theme: Theme,
    starts: Rc<[usize]>,
    /// The line that takes more letters, which gives the width of the text.
    longest: usize,
    /// Colors and marks, in order and without overlaps.
    styles: Rc<[(Range<usize>, HighlightStyle)]>,
}

impl EventEmitter<InputChange> for CodeEditor {}

impl CodeEditor {
    /// Creates an empty editor. `label` is the name announced by screen readers, such as
    /// the name of the file.
    pub fn new(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            label: label.into(),
            text: TextBuffer::default(),
            indent: Indent {
                size: 4,
                hard_tabs: false,
            },
            comment: SharedString::default(),
            line_numbers: true,
            read_only: false,
            highlighter: None,
            marks: Vec::new(),
            scroll: ScrollHandle::new(),
            reveal_caret: false,
            goal_x: None,
            tab_leaves: false,
            painted: None,
            document: None,
        }
    }

    /// Sets the initial code.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.open(&value.into());
        self
    }

    /// Sets how many columns a level of indentation has. The default is 4.
    pub fn tab_size(mut self, columns: usize) -> Self {
        self.indent.size = columns.max(1);
        self
    }

    /// Indents with a tab instead of spaces.
    pub fn hard_tabs(mut self, hard_tabs: bool) -> Self {
        self.indent.hard_tabs = hard_tabs;
        self
    }

    /// Sets what starts a comment that goes to the end of the line, such as `//`. With it,
    /// Ctrl+/ comments the selected lines, or Cmd+/ on macOS.
    pub fn line_comment(mut self, prefix: impl Into<SharedString>) -> Self {
        self.comment = prefix.into();
        self
    }

    /// Shows or hides the numbers of the lines. They show by default.
    pub fn line_numbers(mut self, line_numbers: bool) -> Self {
        self.line_numbers = line_numbers;
        self
    }

    /// When read-only, the user can move, select and copy, but not change the code.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Colors the code. The function gives the look of parts of it, by their positions in
    /// bytes and in order. It runs again when the code or the theme changes, before the
    /// frame is drawn, so it has to be fast.
    ///
    /// ```
    /// # use gpui::{App, AppContext, Entity, HighlightStyle};
    /// # use ruxtui::{ActiveTheme, CodeEditor};
    /// # fn example(cx: &mut App) -> Entity<CodeEditor> {
    /// cx.new(|cx| {
    ///     CodeEditor::new("Code", cx).highlighter(|code, cx| {
    ///         let keyword = HighlightStyle::color(cx.theme().colors.info);
    ///         let found = code.match_indices("let ");
    ///         found.map(|(at, _)| (at..at + 3, keyword)).collect()
    ///     })
    /// })
    /// # }
    /// ```
    pub fn highlighter(
        mut self,
        highlighter: impl Fn(&str, &App) -> Vec<(Range<usize>, HighlightStyle)> + 'static,
    ) -> Self {
        self.highlighter = Some(Rc::new(highlighter));
        self
    }

    /// Current code. Lines end with `\n`.
    pub fn value(&self) -> &SharedString {
        &self.text.value
    }

    /// Replaces the code, puts the caret at its start and clears the undo history and the
    /// marks. Does not emit [`InputChange::Change`].
    pub fn set_value(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.open(&value.into());
        cx.notify();
    }

    /// Allows or stops changes in an existing editor.
    pub fn set_read_only(&mut self, read_only: bool, cx: &mut Context<Self>) {
        self.read_only = read_only;
        cx.notify();
    }

    /// Adds a look over the colors of the code, such as an underline for an error or a
    /// background for what a search found, by positions in bytes. The marks stay where they
    /// are when the code changes, so set them again on [`InputChange::Change`].
    pub fn set_marks(
        &mut self,
        marks: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
        cx: &mut Context<Self>,
    ) {
        self.marks = marks.into_iter().collect();
        self.document = None;
        cx.notify();
    }

    /// Selected code, in bytes. It is empty when there is only a caret.
    pub fn selection(&self) -> Range<usize> {
        self.text.selection.clone()
    }

    /// Selects a part of the code, in bytes, and scrolls to it. An empty range only moves
    /// the caret. Ends out of the code, or in the middle of a letter, go to the closest
    /// place before.
    pub fn select(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let [start, end] =
            [range.start, range.end].map(|at| self.text.value.floor_char_boundary(at));
        self.text.select(start, end);
        self.caret_moved();
        cx.notify();
    }

    /// Line and column of the caret, counting from 1, for a status bar. Moving the caret
    /// notifies the editor, so follow it with `cx.observe`.
    pub fn caret(&self) -> (usize, usize) {
        let before = &self.text.value[..self.text.cursor()];
        let line = before.matches('\n').count() + 1;
        let start = lines::line_start(before, before.len());
        (line, before[start..].chars().count() + 1)
    }

    fn open(&mut self, value: &str) {
        self.replace_value(value);
        self.text.selection = 0..0;
        self.marks.clear();
        self.document = None;
    }

    /// Brings the document up to date with the text and the theme.
    fn update_document(&mut self, cx: &App) {
        let theme = cx.theme();
        let current = self.document.as_ref().is_some_and(|document| {
            document.value == self.text.value
                && document.theme.colors == theme.colors
                && document.theme.mode == theme.mode
        });
        if current {
            return;
        }
        let value = self.text.value.clone();
        let colors = self
            .highlighter
            .as_ref()
            .map_or_else(Vec::new, |highlight| highlight(&value, cx));
        let marks = self
            .marks
            .iter()
            .filter(|(range, _)| value.get(range.clone()).is_some())
            .cloned();
        let starts = lines::starts(&value);
        let longest = (0..starts.len())
            .max_by_key(|line| self.indent.shown(line_of(&value, &starts, *line)).len())
            .unwrap_or(0);
        self.document = Some(Document {
            theme: theme.clone(),
            styles: combine_highlights(usable(&value, colors), marks).collect(),
            starts: starts.into(),
            longest,
            value,
        });
    }

    /// A line without colors, as in the last frame. The positions in it are the ones of
    /// [`Indent::shown`].
    fn shape(&self, line: Range<usize>, window: &Window) -> Option<(&Painted, ShapedLine)> {
        let painted = self.painted.as_ref()?;
        let shown = SharedString::from(self.indent.shown(&self.text.value[line]));
        let run = TextRun {
            len: shown.len(),
            ..painted.run.clone()
        };
        let shaped = window
            .text_system()
            .shape_line(shown, painted.font_size, &[run], None);
        Some((painted, shaped))
    }

    fn line_at(&self, offset: usize) -> Range<usize> {
        let value = &self.text.value;
        lines::line_start(value, offset)..lines::line_end(value, offset)
    }

    fn x_of(&self, offset: usize, window: &Window) -> Option<Pixels> {
        let line = self.line_at(offset);
        let shown = self
            .indent
            .to_shown(&self.text.value[line.clone()], offset - line.start);
        let (_, shaped) = self.shape(line, window)?;
        Some(shaped.x_for_index(shown))
    }

    fn offset_in(&self, line: Range<usize>, x: Pixels, window: &Window) -> Option<usize> {
        let (_, shaped) = self.shape(line.clone(), window)?;
        let shown = textarea::closest_index(&shaped, x);
        let code = &self.text.value[line.clone()];
        Some(line.start + self.indent.offset_of_shown(code, shown))
    }

    fn go_down(&mut self, count: isize, extend: bool, window: &Window, cx: &mut Context<Self>) {
        let from = match (extend, count < 0) {
            (true, _) => self.text.cursor(),
            (false, true) => self.text.selection.start,
            (false, false) => self.text.selection.end,
        };
        let Some(x) = self.goal_x.or_else(|| self.x_of(from, window)) else {
            return;
        };
        let starts = lines::starts(&self.text.value);
        let line = starts.partition_point(|start| *start <= from) - 1;
        let target = line as isize + count;
        if target < 0 {
            self.go_to(0, extend, window, cx);
        } else if let Some(start) = starts.get(target as usize) {
            let landing = self.line_at(*start);
            let offset = self.offset_in(landing, x, window).unwrap_or(*start);
            self.go_to(offset, extend, window, cx);
            self.goal_x = Some(x);
        } else {
            self.go_to(self.text.value.len(), extend, window, cx);
        }
    }

    /// Lines that Page Up and Page Down move by: one less than fit, to keep some context.
    fn page(&self) -> isize {
        self.painted.as_ref().map_or(1, |painted| {
            let visible = self.scroll.bounds().size.height / painted.line_height;
            (visible as isize - 1).max(1)
        })
    }

    fn apply(&mut self, edit: Edit, window: &Window, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        let reversed = self.text.selection_reversed;
        let range = self.text.range_to_utf16(&edit.range);
        self.insert(Some(range), &edit.text, window, cx);
        let Range { start, end } = edit.selection;
        if reversed {
            TextEditor::select(self, end, start, window, cx);
        } else {
            TextEditor::select(self, start, end, window, cx);
        }
    }

    fn enter(&mut self, window: &Window, cx: &mut Context<Self>) {
        let edit = lines::new_line(&self.text.value, &self.text.selection, self.indent);
        self.apply(edit, window, cx);
    }

    fn indent_lines(&mut self, _: &IndentLines, window: &mut Window, cx: &mut Context<Self>) {
        if self.gives_tab_away(cx) {
            return;
        }
        let edit = lines::indent(&self.text.value, &self.text.selection, self.indent);
        self.apply(edit, window, cx);
    }

    fn outdent_lines(&mut self, _: &OutdentLines, window: &mut Window, cx: &mut Context<Self>) {
        if self.gives_tab_away(cx) {
            return;
        }
        let edit = lines::outdent(&self.text.value, &self.text.selection, self.indent);
        self.apply(edit, window, cx);
    }

    fn gives_tab_away(&mut self, cx: &mut Context<Self>) -> bool {
        let leaves = std::mem::take(&mut self.tab_leaves) || self.read_only;
        if leaves {
            cx.propagate();
        }
        leaves
    }

    fn move_lines(&mut self, down: bool, window: &Window, cx: &mut Context<Self>) {
        let edit = lines::move_lines(&self.text.value, &self.text.selection, down);
        if let Some(edit) = edit {
            self.apply(edit, window, cx);
        }
    }

    fn toggle_comment(&mut self, _: &ToggleComment, window: &mut Window, cx: &mut Context<Self>) {
        if self.comment.is_empty() {
            return cx.propagate();
        }
        let edit = lines::toggle_comment(&self.text.value, &self.text.selection, &self.comment);
        self.apply(edit, window, cx);
    }

    /// Escape has no action, so that what is around the editor also gets it.
    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, _: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            self.tab_leaves = true;
        }
    }
}

/// A line without its line break.
fn line_of<'a>(value: &'a str, starts: &[usize], line: usize) -> &'a str {
    let end = starts.get(line + 1).map_or(value.len(), |next| next - 1);
    &value[starts[line]..end]
}

impl TextEditor for CodeEditor {
    fn buffer(&self) -> &TextBuffer {
        &self.text
    }

    fn buffer_mut(&mut self) -> &mut TextBuffer {
        &mut self.text
    }

    fn clean(text: &str) -> String {
        text.replace("\r\n", "\n").replace('\r', "\n")
    }

    fn is_editable(&self) -> bool {
        !self.read_only
    }

    fn offset_at(&self, position: Point<Pixels>, window: &Window) -> usize {
        let Some(painted) = &self.painted else {
            return 0;
        };
        let position = position - painted.origin;
        let starts = lines::starts(&self.text.value);
        let line = ((position.y / painted.line_height).max(0.) as usize).min(starts.len() - 1);
        let line = self.line_at(starts[line]);
        self.offset_in(line, position.x, window).unwrap_or(0)
    }

    fn paragraph_at(&self, offset: usize) -> Range<usize> {
        self.line_at(offset)
    }

    fn caret_moved(&mut self) {
        self.reveal_caret = true;
        self.goal_x = None;
        self.tab_leaves = false;
    }

    /// Goes to the first letter of the code, and from there to the start of the line.
    fn go_to_line_start(&mut self, extend: bool, window: &Window, cx: &mut Context<Self>) {
        let caret = self.text.cursor();
        let line = self.line_at(caret);
        let code = line.start + lines::indentation(&self.text.value[line.clone()]).len();
        let target = if caret == code { line.start } else { code };
        self.go_to(target, extend, window, cx);
    }

    fn go_to_line_end(&mut self, extend: bool, window: &Window, cx: &mut Context<Self>) {
        let end = self.line_at(self.text.cursor()).end;
        self.go_to(end, extend, window, cx);
    }
}

impl EntityInputHandler for CodeEditor {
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
        TextEditor::select(self, range.start, range.end, window, cx);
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
        if range.is_none() && self.text.marked.is_none() {
            let (value, selection) = (&self.text.value, &self.text.selection);
            if let Some(edit) = lines::close_bracket(value, selection, text, self.indent) {
                return self.apply(edit, window, cx);
            }
        }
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

    /// The part of the range in its first line, where the IME opens its window.
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.text.range_from_utf16(&range);
        let end = range.end.min(self.line_at(range.start).end);
        let (left, right) = (self.x_of(range.start, window)?, self.x_of(end, window)?);
        let line = self.text.value[..range.start].matches('\n').count();
        let painted = self.painted.as_ref()?;
        let top = painted.line_height * line as f32;
        Some(Bounds::from_corners(
            painted.origin + point(left, top),
            painted.origin + point(right, top + painted.line_height),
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

impl Focusable for CodeEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CodeEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.update_document(cx);
        let id = ("ruxtui-code-editor", cx.entity_id());
        let scrolling = Scrolling::new(&id.into(), ScrollAxes::Both, window, cx);
        scrolling.follow(&self.scroll, cx);
        let wheel = scrolling.clone();
        let content = EditorText {
            editor: cx.entity(),
        }
        .into_any_element();

        let field = monospace(div(), cx)
            .id(id)
            .debug_selector(|| "ruxtui-code-editor".into())
            .role(Role::MultilineTextInput)
            .aria_label(self.label.clone())
            .aria_value(self.text.value.clone())
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .text_color(cx.theme().colors.foreground)
            .text_token(text::SM)
            .on_scroll(move |_, _, cx| wheel.after_wheel(cx));
        focus::track(text_editor::with_editing(field, cx), &self.focus, cx)
            .key_context("RuxtuiInput RuxtuiTextarea RuxtuiCodeEditor")
            .cursor(CursorStyle::IBeam)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(Self::indent_lines))
            .on_action(cx.listener(Self::outdent_lines))
            .on_action(cx.listener(Self::toggle_comment))
            .on_action(cx.listener(|this, _: &MoveUp, window, cx| {
                this.move_lines(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveDown, window, cx| {
                this.move_lines(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Enter, window, cx| this.enter(window, cx)))
            .on_action(cx.listener(|this, _: &NewLine, window, cx| this.enter(window, cx)))
            .on_action(cx.listener(|_, _: &Submit, _, cx| cx.emit(InputChange::Submit)))
            .on_action(cx.listener(|this, _: &Up, window, cx| {
                this.go_down(-1, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Down, window, cx| {
                this.go_down(1, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &PageUp, window, cx| {
                this.go_down(-this.page(), false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &PageDown, window, cx| {
                this.go_down(this.page(), false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &TextStart, window, cx| {
                this.go_to(0, false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &TextEnd, window, cx| {
                this.go_to(this.text.value.len(), false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectUp, window, cx| {
                this.go_down(-1, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectDown, window, cx| {
                this.go_down(1, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectPageUp, window, cx| {
                this.go_down(-this.page(), true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectPageDown, window, cx| {
                this.go_down(this.page(), true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectTextStart, window, cx| {
                this.go_to(0, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectTextEnd, window, cx| {
                this.go_to(this.text.value.len(), true, window, cx);
            }))
            .child(viewport(ScrollAxes::Both, &self.scroll, vec![content]))
            .child(scrolling.bars(&self.focus))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use gpui::{
        Entity, Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, px, red,
    };

    use super::*;
    use crate::{
        Input,
        components::testing::{draw, press, size_of},
    };

    const LETTER: f32 = 7.8;
    const ROW: f32 = 18.;
    /// Two digits, the space after them and the one before the code.
    const LEFT: f32 = 2. * LETTER + 24.;

    fn open(
        cx: &mut TestAppContext,
        build: impl FnOnce(CodeEditor) -> CodeEditor,
    ) -> (Entity<CodeEditor>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let editor = cx.new(|cx| build(CodeEditor::new("main.rs", cx)));
        let view = editor.clone();
        let cx = draw(cx, move || {
            div().w(px(200.)).h(px(106.)).child(view.clone())
        });
        cx.update(|window, cx| window.focus(&editor.focus_handle(cx), cx));
        cx.run_until_parked();
        (editor, cx)
    }

    fn open_code<'a>(
        cx: &'a mut TestAppContext,
        code: &'static str,
    ) -> (Entity<CodeEditor>, &'a mut VisualTestContext) {
        open(cx, |editor| editor.default_value(code))
    }

    fn value(editor: &Entity<CodeEditor>, cx: &mut VisualTestContext) -> String {
        editor.read_with(cx, |editor, _| editor.value().to_string())
    }

    fn after_keys(
        editor: &Entity<CodeEditor>,
        cx: &mut VisualTestContext,
        keys: &str,
    ) -> Vec<Range<usize>> {
        keys.split(' ')
            .map(|key| {
                cx.simulate_keystrokes(key);
                editor.read_with(cx, |editor, _| editor.selection())
            })
            .collect()
    }

    fn select(editor: &Entity<CodeEditor>, cx: &mut VisualTestContext, range: Range<usize>) {
        editor.update(cx, |editor, cx| editor.select(range, cx));
        cx.run_until_parked();
    }

    /// Lines and letters that are out of sight.
    fn scrolled(editor: &Entity<CodeEditor>, cx: &mut VisualTestContext) -> (f32, f32) {
        let offset = editor.read_with(cx, |editor, _| editor.scroll.offset());
        (f32::from(-offset.y) / ROW, f32::from(-offset.x) / LETTER)
    }

    fn at(line: usize, column: usize) -> Point<Pixels> {
        point(
            px(LEFT + column as f32 * LETTER + 1.),
            px(8. + (line as f32 + 0.5) * ROW),
        )
    }

    fn numbered(lines: usize) -> String {
        (1..=lines)
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[gpui::test]
    fn fills_its_container_and_starts_at_the_top(cx: &mut TestAppContext) {
        let code = numbered(40);
        let (editor, cx) = open(cx, |editor| editor.default_value(code));
        assert_eq!(size_of(cx, "ruxtui-code-editor"), (200., 106.));
        assert_eq!(scrolled(&editor, cx), (0., 0.));
        assert_eq!(editor.read_with(cx, |editor, _| editor.caret()), (1, 1));
    }

    #[gpui::test]
    fn types_and_keeps_the_indentation(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, |editor| editor);
        cx.simulate_input("if x {");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("a");
        cx.simulate_keystrokes("shift-enter");
        cx.simulate_input("}");
        assert_eq!(value(&editor, cx), "if x {\n    a\n}");
        assert_eq!(editor.read_with(cx, |editor, _| editor.caret()), (3, 2));
        cx.simulate_keystrokes("secondary-z");
        assert_eq!(value(&editor, cx), "if x {\n    a\n    ");
    }

    #[gpui::test]
    fn tab_indents_the_selected_lines_and_back(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, |editor| editor.default_value("a\nb").tab_size(2));
        assert_eq!(
            after_keys(&editor, cx, "secondary-a tab"),
            [0..3, 2..7],
            "the selection stays"
        );
        assert_eq!(value(&editor, cx), "  a\n  b");
        cx.simulate_keystrokes("shift-tab");
        assert_eq!(value(&editor, cx), "a\nb");
        cx.simulate_keystrokes("secondary-z");
        assert_eq!(value(&editor, cx), "  a\n  b", "one step each");
    }

    #[gpui::test]
    fn escape_lets_tab_leave(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let editor = cx.new(|cx| CodeEditor::new("Code", cx).hard_tabs(true));
        let next = cx.new(|cx| Input::new("Next", cx));
        let children = (editor.clone(), next.clone());
        let cx = draw(cx, move || {
            div()
                .w(px(200.))
                .child(div().h(px(100.)).child(children.0.clone()))
                .child(children.1.clone())
        });
        press(cx, "tab tab");
        assert_eq!(value(&editor, cx), "\t");
        press(cx, "escape a tab");
        assert_eq!(value(&editor, cx), "\ta\t", "only the next key counts");
        press(cx, "escape tab b");
        assert_eq!(next.read_with(cx, |next, _| next.value().clone()), "b");
        press(cx, "shift-tab");
        editor.update(cx, |editor, cx| editor.set_read_only(true, cx));
        press(cx, "tab c");
        assert_eq!(value(&editor, cx), "\ta\t");
        assert_eq!(next.read_with(cx, |next, _| next.value().clone()), "bc");
    }

    #[gpui::test]
    fn moves_and_comments_lines(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, |editor| editor.default_value("a\nb").line_comment("#"));
        cx.simulate_keystrokes("alt-up alt-down");
        assert_eq!(value(&editor, cx), "b\na");
        cx.simulate_keystrokes("secondary-/");
        assert_eq!(value(&editor, cx), "b\n# a");
        cx.simulate_keystrokes("secondary-/ alt-up");
        assert_eq!(value(&editor, cx), "a\nb");
    }

    #[gpui::test]
    fn does_not_comment_without_a_prefix(cx: &mut TestAppContext) {
        let (editor, cx) = open_code(cx, "a");
        cx.simulate_keystrokes("secondary-/");
        assert_eq!(value(&editor, cx), "a");
    }

    #[gpui::test]
    fn a_selection_made_backwards_stays_so(cx: &mut TestAppContext) {
        let (editor, cx) = open_code(cx, "ab\ncd");
        select(&editor, cx, 5..5);
        assert_eq!(
            after_keys(&editor, cx, "shift-up tab shift-right"),
            [2..5, 6..13, 7..13]
        );
    }

    #[gpui::test]
    fn up_and_down_keep_the_column(cx: &mut TestAppContext) {
        let (editor, cx) = open_code(cx, "abcdef\nab\nabcdefg");
        select(&editor, cx, 5..5);
        assert_eq!(
            after_keys(&editor, cx, "down down down up shift-up up up"),
            [9..9, 15..15, 17..17, 9..9, 6..9, 0..0, 0..0]
        );
    }

    #[gpui::test]
    fn reaches_the_edges(cx: &mut TestAppContext) {
        let (editor, cx) = open_code(cx, "  ab\ncd");
        assert_eq!(
            after_keys(
                &editor,
                cx,
                "home home end shift-home secondary-end secondary-shift-home secondary-home secondary-shift-end"
            ),
            [2..2, 0..0, 4..4, 2..4, 7..7, 0..7, 0..0, 0..7]
        );
    }

    #[gpui::test]
    fn pages_move_by_what_fits(cx: &mut TestAppContext) {
        let code = numbered(9);
        let (editor, cx) = open(cx, |editor| editor.default_value(code));
        assert_eq!(
            after_keys(
                &editor,
                cx,
                "pagedown pageup shift-pagedown shift-pageup pagedown pagedown pagedown"
            ),
            [8..8, 0..0, 0..8, 0..0, 8..8, 16..16, 17..17]
        );
    }

    #[gpui::test]
    fn scrolls_to_the_caret(cx: &mut TestAppContext) {
        let code = numbered(40);
        let (editor, cx) = open(cx, |editor| editor.default_value(code));
        cx.simulate_keystrokes("secondary-end");
        let (line, _) = scrolled(&editor, cx);
        assert_eq!(line, 40. - 5.);
        cx.simulate_keystrokes("up up");
        assert_eq!(scrolled(&editor, cx).0, 35., "it only moves when it has to");
        editor.update(cx, |editor, cx| editor.set_value("x".repeat(80), cx));
        cx.run_until_parked();
        assert_eq!(scrolled(&editor, cx), (0., 0.));
        cx.simulate_keystrokes("end");
        assert!(scrolled(&editor, cx).1 > 50.);
        cx.simulate_keystrokes("home");
        assert_eq!(scrolled(&editor, cx).1, 0.);
    }

    #[gpui::test]
    fn the_wheel_scrolls_without_the_caret(cx: &mut TestAppContext) {
        let code = numbered(40);
        let (editor, cx) = open(cx, |editor| editor.default_value(code));
        cx.simulate_event(ScrollEvent {
            position: at(1, 1),
            delta: ScrollDelta::Pixels(point(px(0.), px(-10. * ROW))),
            ..Default::default()
        });
        assert_eq!(scrolled(&editor, cx).0, 10.);
        cx.simulate_click(at(1, 0), Modifiers::default());
        assert_eq!(editor.read_with(cx, |editor, _| editor.caret()), (12, 1));
        cx.simulate_input("x");
        assert_eq!(scrolled(&editor, cx).0, 10.);
    }

    #[gpui::test]
    fn a_click_finds_the_place_after_a_tab(cx: &mut TestAppContext) {
        let (editor, cx) = open_code(cx, "a\tbc\n");
        for (column, expected) in [(0, 0..0), (1, 1..1), (4, 2..2), (5, 3..3), (9, 4..4)] {
            cx.simulate_click(at(0, column), Modifiers::default());
            let selection = editor.read_with(cx, |editor, _| editor.selection());
            assert_eq!(selection, expected, "column {column}");
        }
        cx.simulate_click(at(4, 0), Modifiers::default());
        assert_eq!(editor.read_with(cx, |editor, _| editor.selection()), 5..5);
    }

    #[gpui::test]
    fn without_numbers_the_code_goes_to_the_left(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, |editor| {
            editor.default_value("abcdef").line_numbers(false)
        });
        cx.simulate_click(point(px(12. + 3. * LETTER), px(17.)), Modifiers::default());
        assert_eq!(editor.read_with(cx, |editor, _| editor.selection()), 3..3);
    }

    #[gpui::test]
    fn read_only_code_can_be_copied(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, |editor| editor.default_value("ab").read_only(true));
        cx.simulate_input("x");
        cx.simulate_keystrokes("secondary-a secondary-x backspace enter alt-up secondary-z");
        assert_eq!(value(&editor, cx), "ab");
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("ab"));
    }

    #[gpui::test]
    fn colors_only_run_again_when_something_changes(cx: &mut TestAppContext) {
        let runs = Rc::new(Cell::new(0));
        let count = runs.clone();
        let (editor, cx) = open(cx, |editor| {
            editor.default_value("let é = 1;").highlighter(move |_, _| {
                count.set(count.get() + 1);
                let style = HighlightStyle::color(red());
                vec![(0..3, style), (0..1, style), (5..99, style)]
            })
        });
        assert_eq!(runs.get(), 1);
        cx.simulate_keystrokes("right");
        assert_eq!(runs.get(), 1);
        cx.simulate_input("x");
        assert_eq!(runs.get(), 2);
        cx.update(|_, cx| Theme::dark().apply(cx));
        cx.run_until_parked();
        assert_eq!(runs.get(), 3);

        let mark = HighlightStyle {
            background_color: Some(red()),
            ..HighlightStyle::default()
        };
        editor.update(cx, |editor, cx| {
            editor.set_marks([(1..8, mark), (2..99, mark)], cx);
        });
        cx.run_until_parked();
        let styles = editor.read_with(cx, |editor, _| {
            editor.document.as_ref().unwrap().styles.clone()
        });
        let parts: Vec<_> = styles.iter().map(|(range, _)| range.clone()).collect();
        assert_eq!(parts, [0..1, 1..3, 3..8]);
    }

    #[gpui::test]
    fn selects_from_code_even_out_of_range(cx: &mut TestAppContext) {
        let (editor, cx) = open_code(cx, "é\nb");
        select(&editor, cx, 1..90);
        assert_eq!(editor.read_with(cx, |editor, _| editor.selection()), 0..4);
        assert_eq!(editor.read_with(cx, |editor, _| editor.caret()), (2, 2));
    }

    #[gpui::test]
    fn reports_changes_and_submits(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, |editor| editor);
        let events = Rc::new(RefCell::new(Vec::new()));
        let log = events.clone();
        cx.update(|_, cx| {
            cx.subscribe(&editor, move |_, event: &InputChange, _| {
                log.borrow_mut().push(event.clone());
            })
            .detach();
        });
        cx.simulate_keystrokes("a secondary-enter");
        assert_eq!(
            *events.borrow(),
            [InputChange::Change("a".into()), InputChange::Submit]
        );
    }

    #[gpui::test]
    fn input_method_composes_and_finds_its_place(cx: &mut TestAppContext) {
        let (editor, cx) = open_code(cx, "a\n");
        select(&editor, cx, 2..2);
        cx.update(|window, cx| {
            editor.update(cx, |editor, cx| {
                editor.replace_and_mark_text_in_range(None, "ni", None, window, cx);
                assert_eq!(editor.marked_text_range(window, cx), Some(2..4));
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            editor.update(cx, |editor, cx| {
                let unused = Bounds::default();
                let bounds = editor.bounds_for_range(2..4, unused, window, cx).unwrap();
                assert_eq!(bounds.origin.y, px(8. + ROW));
                assert_eq!(bounds.size.height, px(ROW));
                editor.replace_text_in_range(None, "你", window, cx);
                assert_eq!(editor.value(), "a\n你");
                assert_eq!(editor.text_length_utf16(window, cx), Some(3));
                editor.set_selected_text_range(0..1, window, cx);
                let selected = editor.selected_text_range(false, window, cx).unwrap();
                assert_eq!(selected.range, 0..1);
                let mut adjusted = None;
                let text = editor.text_for_range(0..1, &mut adjusted, window, cx);
                assert_eq!(text.as_deref(), Some("a"));
                let index = editor.character_index_for_point(at(1, 0), window, cx);
                assert_eq!(index, Some(2));
                editor.unmark_text(window, cx);
                assert_eq!(editor.marked_text_range(window, cx), None);
            });
        });
    }

    #[gpui::test]
    fn does_nothing_before_the_first_frame(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let editor = cx.new(|cx| CodeEditor::new("Code", cx).default_value("a\nb"));
        let cx = draw(cx, || div());
        cx.update(|window, cx| {
            editor.update(cx, |editor, cx| {
                editor.go_down(1, false, window, cx);
                assert_eq!(editor.offset_at(Point::default(), window), 0);
                assert_eq!((editor.selection(), editor.page()), (0..0, 1));
            });
        });
    }
}
