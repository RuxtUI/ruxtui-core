use std::ops::Range;

use gpui::{
    App, Axis, Bounds, ContentMask, Element, ElementId, ElementInputHandler, Entity,
    GlobalElementId, HighlightStyle, Hsla, InspectorElementId, LayoutId, PaintQuad, Pixels, Point,
    ShapedLine, SharedString, Style, TextAlign, TextRun, TextStyle, UnderlineStyle, Window,
    combine_highlights, fill, point, px, relative, size,
};

use super::{CodeEditor, Painted, line_of};
use crate::{
    ActiveTheme,
    components::{
        scroll_area::shift_into_view,
        text_editor,
        textarea::{CARET_WIDTH, LINE_BREAK_WIDTH},
    },
};

const PADDING_Y: Pixels = px(8.);
const PADDING_X: Pixels = px(12.);
/// Digits that the numbers have room for, so that short files line up.
const MIN_DIGITS: usize = 2;

/// Paints the numbers, the code, the selection and the caret of the lines on screen.
pub(super) struct EditorText {
    pub editor: Entity<CodeEditor>,
}

pub(super) struct Typography {
    style: TextStyle,
    font_size: Pixels,
    line_height: Pixels,
    /// Width of the numbers with the space around them.
    gutter: Pixels,
}

impl Typography {
    fn shape(&self, text: SharedString, runs: &[TextRun], window: &Window) -> ShapedLine {
        window
            .text_system()
            .shape_line(text, self.font_size, runs, None)
    }

    fn plain(&self, text: SharedString, color: Hsla, window: &Window) -> ShapedLine {
        let run = TextRun {
            color,
            ..self.style.to_run(text.len())
        };
        self.shape(text, &[run], window)
    }
}

pub(super) struct Prepaint {
    /// Where the code shows, without the numbers.
    code_area: Bounds<Pixels>,
    /// Number, code and top left of each line on screen.
    lines: Vec<(Option<ShapedLine>, ShapedLine, Point<Pixels>)>,
    current_line: Option<PaintQuad>,
    selection: Vec<PaintQuad>,
    caret: Option<PaintQuad>,
}

impl EditorText {
    /// Code of a line with its colors.
    fn line(&self, index: usize, typography: &Typography, window: &Window, cx: &App) -> ShapedLine {
        let editor = self.editor.read(cx);
        let Some(document) = &editor.document else {
            return ShapedLine::default();
        };
        let code = line_of(&document.value, &document.starts, index);
        let start = document.starts[index];
        let line = start..start + code.len();
        let inside = |range: &Range<usize>| {
            let (from, to) = (range.start.max(line.start), range.end.min(line.end));
            (from < to).then(|| {
                let [from, to] = [from, to].map(|at| editor.indent.to_shown(code, at - line.start));
                from..to
            })
        };
        let first = document
            .styles
            .partition_point(|(range, _)| range.end <= line.start);
        let styles = document.styles[first..]
            .iter()
            .take_while(|(range, _)| range.start < line.end)
            .filter_map(|(range, style)| Some((inside(range)?, *style)));
        // Text that the input method can still change.
        let composed = editor.text.marked.as_ref().and_then(inside).map(|range| {
            let underline = UnderlineStyle {
                thickness: px(1.),
                ..UnderlineStyle::default()
            };
            (
                range,
                HighlightStyle {
                    underline: Some(underline),
                    ..HighlightStyle::default()
                },
            )
        });

        let shown = editor.indent.shown(code);
        let mut runs = Vec::new();
        let mut end = 0;
        for (range, style) in combine_highlights(styles, composed) {
            if range.start > end {
                runs.push(typography.style.to_run(range.start - end));
            }
            end = range.end;
            runs.push(
                typography
                    .style
                    .clone()
                    .highlight(style)
                    .to_run(range.len()),
            );
        }
        if shown.len() > end {
            runs.push(typography.style.to_run(shown.len() - end));
        }
        typography.shape(shown.into(), &runs, window)
    }
}

impl Element for EditorText {
    type RequestLayoutState = Typography;
    type PrepaintState = Prepaint;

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
    ) -> (LayoutId, Typography) {
        let style = window.text_style();
        let mut typography = Typography {
            font_size: style.font_size.to_pixels(window.rem_size()),
            line_height: window.line_height(),
            style,
            gutter: px(0.),
        };
        let editor = self.editor.read(cx);
        let (count, longest) = editor
            .document
            .as_ref()
            .map_or((1, 0), |document| (document.starts.len(), document.longest));
        if editor.line_numbers {
            let digits = count.to_string().len().max(MIN_DIGITS);
            let color = typography.style.color;
            let widest = typography.plain("0".repeat(digits).into(), color, window);
            typography.gutter = widest.width + PADDING_X;
        }
        let code_width = self.line(longest, &typography, window, cx).width;

        let mut style = Style::default();
        let width = typography.gutter + PADDING_X * 2. + code_width + CARET_WIDTH;
        style.size.width = width.into();
        style.min_size.width = relative(1.).into();
        style.size.height = (typography.line_height * count as f32 + PADDING_Y * 2.).into();
        (window.request_layout(style, None, cx), typography)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        typography: &mut Typography,
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let colors = cx.theme().colors.clone();
        let line_height = typography.line_height;
        let editor = self.editor.read(cx);
        let scroll = editor.scroll.clone();
        let view = scroll.bounds();
        let focused = editor.focus.is_focused(window);
        let selected = editor.text.selection.clone();
        let cursor = editor.text.cursor();
        let starts = editor
            .document
            .as_ref()
            .map_or_else(|| [0].into(), |document| document.starts.clone());
        let caret_line = starts.partition_point(|start| *start <= cursor) - 1;
        let caret_x = editor_x(editor, &starts, caret_line, cursor, |index| {
            self.line(index, typography, window, cx)
        });

        let inset = typography.gutter + PADDING_X;
        let mut origin = bounds.origin + point(inset, PADDING_Y);
        if editor.reveal_caret {
            let caret = Bounds::new(
                origin + point(caret_x, line_height * caret_line as f32),
                size(CARET_WIDTH, line_height),
            );
            // With the space around the code, so that the edges of the text show it.
            let target = Bounds::from_corners(
                caret.origin - point(inset, PADDING_Y),
                caret.bottom_right() + point(PADDING_X, PADDING_Y),
            );
            let limit = scroll.max_offset();
            let offset = scroll.offset();
            let next = point(
                (offset.x + shift_into_view(target, view, Axis::Horizontal))
                    .clamp(-limit.x, px(0.)),
                (offset.y + shift_into_view(target, view, Axis::Vertical)).clamp(-limit.y, px(0.)),
            );
            if next != offset {
                scroll.set_offset(next);
                origin += next - offset;
                // The scrollbars already have their place in this frame.
                window.defer(cx, |window, _| window.refresh());
            }
        }

        let top_of = |line: usize| origin.y + line_height * line as f32;
        let first = ((view.top() - origin.y) / line_height).max(0.) as usize;
        let last = ((view.bottom() - origin.y) / line_height).max(0.).ceil() as usize;
        let visible = first.min(starts.len())..last.min(starts.len());

        let editor = self.editor.read(cx);
        let mut lines = Vec::with_capacity(visible.len());
        let mut selection = Vec::new();
        for index in visible {
            let code = self.line(index, typography, window, cx);
            let place = point(origin.x, top_of(index));
            let end = starts.get(index + 1).map_or(usize::MAX, |next| next - 1);
            let has_break = selected.start <= end && selected.end > end;
            let (from, to) = (selected.start.max(starts[index]), selected.end.min(end));
            if from < to || has_break {
                let x = |offset| editor_x(editor, &starts, index, offset, |_| code.clone());
                let line_break = if has_break { LINE_BREAK_WIDTH } else { px(0.) };
                selection.push(fill(
                    Bounds::from_corners(
                        place + point(x(from), px(0.)),
                        place + point(x(to) + line_break, line_height),
                    ),
                    colors.primary.opacity(0.2),
                ));
            }
            let number = editor.line_numbers.then(|| {
                let color = if index == caret_line && focused {
                    colors.foreground
                } else {
                    colors.muted_foreground
                };
                typography.plain((index + 1).to_string().into(), color, window)
            });
            lines.push((number, code, place));
        }

        let has_caret = focused && selected.is_empty();
        let current_line = has_caret.then(|| {
            let area = Bounds::new(
                point(view.left(), top_of(caret_line)),
                size(view.size.width, line_height),
            );
            fill(area, colors.muted.opacity(0.5))
        });
        let caret = has_caret.then(|| {
            let inset = line_height * 0.1;
            let area = Bounds::new(
                point(origin.x + caret_x, top_of(caret_line) + inset),
                size(CARET_WIDTH, line_height - inset * 2.),
            );
            fill(area, colors.foreground)
        });
        let painted = Painted {
            run: typography.style.to_run(0),
            font_size: typography.font_size,
            line_height,
            origin,
        };
        self.editor.update(cx, |editor, _| {
            editor.reveal_caret = false;
            editor.painted = Some(painted);
        });
        Prepaint {
            code_area: Bounds::from_corners(
                view.origin + point(typography.gutter, px(0.)),
                view.bottom_right(),
            ),
            lines,
            current_line,
            selection,
            caret,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        typography: &mut Typography,
        prepaint: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let editor = self.editor.read(cx);
        let (focus, selecting) = (editor.focus.clone(), editor.text.selecting);
        let view = editor.scroll.bounds();
        window.handle_input(
            &focus,
            ElementInputHandler::new(view, self.editor.clone()),
            cx,
        );

        let line_height = typography.line_height;
        if let Some(area) = prepaint.current_line.take() {
            window.paint_quad(area);
        }
        for (number, _, place) in &prepaint.lines {
            if let Some(number) = number {
                let left = view.left() + typography.gutter - number.width;
                // A failure here is glyph rasterization; the next frame tries again.
                let _ = number.paint(
                    point(left, place.y),
                    line_height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        }
        let bounds = prepaint.code_area;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for (_, code, place) in &prepaint.lines {
                let _ =
                    code.paint_background(*place, line_height, TextAlign::Left, None, window, cx);
            }
            for area in prepaint.selection.drain(..) {
                window.paint_quad(area);
            }
            for (_, code, place) in &prepaint.lines {
                let _ = code.paint(*place, line_height, TextAlign::Left, None, window, cx);
            }
            if let Some(caret) = prepaint.caret.take() {
                window.paint_quad(caret);
            }
        });

        if selecting {
            text_editor::track_selection(&self.editor, window);
        }
    }
}

/// Distance from the start of a line to a position in it.
fn editor_x(
    editor: &CodeEditor,
    starts: &[usize],
    line: usize,
    offset: usize,
    shape: impl Fn(usize) -> ShapedLine,
) -> Pixels {
    let code = line_of(&editor.text.value, starts, line);
    let shown = editor.indent.to_shown(code, offset - starts[line]);
    shape(line).x_for_index(shown)
}
