use std::{ops::Range, rc::Rc};

use gpui::{
    AccessibleAction, AnyElement, App, Bounds, ContentMask, Context, CursorStyle, Element,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle,
    Focusable, GlobalElementId, InspectorElementId, IntoElement, KeyBinding, LayoutId, PaintQuad,
    ParentElement, Pixels, Point, Rems, Render, Role, ShapedLine, SharedString, Style, Styled,
    TextAlign, UTF16Selection, Window, actions, div, fill, point, prelude::*, px, relative, size,
    transparent_black,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    ActiveTheme,
    components::{
        Icon, IconName, focus,
        text_editor::{self, TextBuffer, TextEditor},
    },
    tokens::{ControlSize, TextToken as _, space},
};

pub(super) const KEY_CONTEXT: &str = "RuxtuiInput";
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
        /// Selects everything.
        SelectAll,
        /// Copies the selection.
        Copy,
        /// Copies the selection and deletes it.
        Cut,
        /// Inserts the text of the clipboard.
        Paste,
        /// Takes back the last change.
        Undo,
        /// Makes again the last change that was taken back.
        Redo,
        Submit,
    ]
);

/// Registers the key bindings of the text fields, active only while one is focused.
///
/// The keys follow the system of the user, not the build target: in the browser on a
/// Mac they are the Mac ones.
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

    if cx.platform_info().is_mac() {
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
    super::textarea::bind_keys(cx);
    super::code_editor::bind_keys(cx);
    super::command::bind_keys(cx);
    super::selection::bind_keys(cx);
}

/// Events emitted by an [`Input`], a [`Textarea`](super::Textarea) or a
/// [`CodeEditor`](super::CodeEditor). Listen with `cx.subscribe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputChange {
    /// The user changed the text. Carries the new value.
    Change(SharedString),
    /// Enter was pressed. In a [`Textarea`](super::Textarea) or a
    /// [`CodeEditor`](super::CodeEditor), Ctrl+Enter or Cmd+Enter.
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
    pub(super) label: SharedString,
    text: TextBuffer,
    pub(super) placeholder: SharedString,
    pub(super) size: ControlSize,
    pub(super) disabled: bool,
    pub(super) invalid: bool,
    pub(super) spin: Option<Spin>,
    scroll: Pixels,
    layout: Option<InputLayout>,
    /// Left and right padding inside an [`InputGroup`](super::InputGroup), which draws
    /// the outline. The group sets it every frame, so the outline returns outside one.
    pub(super) grouped: Option<(Rems, Rems)>,
    /// What the text searches, drawn under it, in the popup of a component that sets it
    /// every frame. It goes inside the field because GPUI only announces an active
    /// descendant that is inside the element with the focus.
    pub(super) results: Option<AnyElement>,
    /// List that an [`Autocomplete`](super::Autocomplete) opens under the field. It sets
    /// this every frame, and it goes inside the field for the same reason as `results`.
    pub(super) suggestions: Option<Suggestions>,
    /// Whether an element around it has the role, the focus and the keys.
    pub(super) focused_by_parent: bool,
}

/// What an [`Autocomplete`](super::Autocomplete) adds to its field.
pub(super) struct Suggestions {
    /// Popup with the list, while it is open.
    pub list: Option<AnyElement>,
}

type StepHandler = Rc<dyn Fn(f64, &mut Window, &mut App)>;

/// What a [`NumberInput`](super::NumberInput) adds to its field. The role and the
/// numbers belong to the element with the focus, or screen readers miss them.
pub(super) struct Spin {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// Moves by a number of steps.
    pub on_step: StepHandler,
    /// Space for the buttons, which are painted over the field.
    pub trailing: Rems,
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
            text: TextBuffer::default(),
            placeholder: SharedString::default(),
            size: ControlSize::default(),
            disabled: false,
            invalid: false,
            spin: None,
            scroll: px(0.),
            layout: None,
            grouped: None,
            results: None,
            suggestions: None,
            focused_by_parent: false,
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

    /// Current text.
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

    fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(InputChange::Submit);
    }
}

impl TextEditor for Input {
    fn buffer(&self) -> &TextBuffer {
        &self.text
    }

    fn buffer_mut(&mut self) -> &mut TextBuffer {
        &mut self.text
    }

    fn clean(text: &str) -> String {
        single_line(text)
    }

    fn offset_at(&self, position: Point<Pixels>, _: &Window) -> usize {
        match &self.layout {
            Some(layout) if !self.text.value.is_empty() => layout
                .line
                .closest_index_for_x(position.x - layout.text_left),
            _ => 0,
        }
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

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.text.range_from_utf16(&range);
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
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.text.offset_to_utf16(self.offset_at(point, window)))
    }
}

impl Focusable for Input {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Input {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let grouped = self.grouped.take();
        let results = self.results.take();
        let suggestions = self.suggestions.take();
        let has_outline = grouped.is_none() && results.is_none();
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
            .when(!self.focused_by_parent, |this| this.role(Role::TextInput))
            .aria_label(self.label.clone())
            .aria_value(self.text.value.clone())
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
            .when_some(ring.filter(|_| has_outline), |this, color| {
                this.child(focus::ring(color, radius))
            })
            .when_some(self.spin.as_ref(), |this, spin| {
                let step = |steps| {
                    let on_step = spin.on_step.clone();
                    move |_: Option<&_>, window: &mut Window, cx: &mut App| {
                        on_step(steps, window, cx);
                    }
                };
                this.role(Role::SpinButton)
                    .aria_numeric_value(spin.value)
                    .aria_numeric_value_step(spin.step)
                    .when(spin.min.is_finite(), |this| {
                        this.aria_min_numeric_value(spin.min)
                    })
                    .when(spin.max.is_finite(), |this| {
                        this.aria_max_numeric_value(spin.max)
                    })
                    .pr(spin.trailing)
                    .when(!self.disabled, |this| {
                        this.on_a11y_action(AccessibleAction::Increment, step(1.))
                            .on_a11y_action(AccessibleAction::Decrement, step(-1.))
                    })
            })
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                let this = text_editor::with_editing(this, cx).cursor(CursorStyle::IBeam);
                if self.focused_by_parent {
                    return this;
                }
                focus::track(this, &self.focus, cx)
                    .key_context(KEY_CONTEXT)
                    // Enter picks a result, and the popup handles it.
                    .when(results.is_none(), |this| {
                        this.on_action(cx.listener(Self::submit))
                    })
            })
            .when_some(grouped, |this, (left, right)| {
                this.h_full()
                    .pl(left)
                    .pr(right)
                    .border_0()
                    .bg(transparent_black())
                    .opacity(1.)
            })
            .when_some(suggestions, |this, suggestions| {
                this.role(Role::EditableComboBox)
                    .aria_expanded(suggestions.list.is_some())
                    .children(suggestions.list)
            })
            .map(|this| {
                let text = InputText { input: cx.entity() };
                let Some(results) = results else {
                    return this.child(text);
                };
                this.role(Role::EditableComboBox)
                    .aria_expanded(true)
                    .flex_col()
                    .items_stretch()
                    .h_auto()
                    .min_h_0()
                    .p_0()
                    .border_0()
                    .bg(transparent_black())
                    .child(search_row(self.size, text, cx))
                    .child(results)
            })
    }
}

/// Outline of a field at the top of a popup. The caret is enough to show the focus.
fn search_row(size: ControlSize, text: InputText, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h(size.height())
        .m(space::XS)
        .mb_0()
        .px(space::SM)
        .rounded(theme.radius)
        .border_1()
        .border_color(colors.input.opacity(0.3))
        .bg(colors.input.opacity(0.3))
        .debug_selector(|| "ruxtui-search".into())
        .child(Icon::new(IconName::Search).color(colors.muted_foreground))
        .child(div().flex_1().min_w_0().child(text))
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
        let (text, runs) =
            text_editor::content(&input.text, &input.placeholder, placeholder_color, &style);
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(text, font_size, &runs, None);

        // Scroll just enough to keep the caret visible, leaving no gap at the end.
        let caret_x = line.x_for_index(input.text.cursor());
        let visible = bounds.size.width - CARET_WIDTH;
        let content = if input.text.value.is_empty() {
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
                    text_left + line.x_for_index(input.text.selection.start),
                    bounds.top(),
                ),
                point(
                    text_left + line.x_for_index(input.text.selection.end),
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
        let has_selection = !input.text.selection.is_empty();
        let selecting = input.text.selecting;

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

        if selecting {
            text_editor::track_selection(&self.input, window);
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

pub(super) fn previous_grapheme(text: &str, offset: usize) -> usize {
    text[..offset]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(index, _)| index)
}

pub(super) fn next_grapheme(text: &str, offset: usize) -> usize {
    text[offset..]
        .graphemes(true)
        .next()
        .map_or(offset, |grapheme| offset + grapheme.len())
}

pub(super) fn previous_word(text: &str, offset: usize) -> usize {
    text.unicode_word_indices()
        .map(|(index, _)| index)
        .take_while(|index| *index < offset)
        .last()
        .unwrap_or(0)
}

pub(super) fn next_word(text: &str, offset: usize) -> usize {
    text.unicode_word_indices()
        .map(|(index, word)| index + word.len())
        .find(|end| *end > offset)
        .unwrap_or(text.len())
}

pub(super) fn word_at(text: &str, offset: usize) -> Range<usize> {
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
