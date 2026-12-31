//! Changes that keep the shape of code: indentation, comments and whole lines.

use std::ops::Range;

/// What to put in the text, and the selection that comes after it.
#[derive(Debug, PartialEq)]
pub(super) struct Edit {
    pub range: Range<usize>,
    pub text: String,
    pub selection: Range<usize>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Indent {
    /// Columns between tab stops.
    pub size: usize,
    pub hard_tabs: bool,
}

impl Indent {
    fn unit(self) -> String {
        if self.hard_tabs {
            "\t".into()
        } else {
            " ".repeat(self.size)
        }
    }

    /// Takes one level out of the start of a line.
    fn removed(self, line: &str) -> &str {
        if let Some(rest) = line.strip_prefix('\t') {
            return rest;
        }
        let spaces = line.bytes().take(self.size).take_while(|b| *b == b' ');
        &line[spaces.count()..]
    }

    /// Column on screen, where a tab goes to the next stop.
    fn column(self, before: &str) -> usize {
        before.chars().fold(0, |column, letter| match letter {
            '\t' => (column / self.size + 1) * self.size,
            _ => column + 1,
        })
    }

    /// The line as it is drawn: spaces in place of the tabs.
    pub fn shown(self, line: &str) -> String {
        let mut shown = String::with_capacity(line.len());
        let mut column = 0;
        for letter in line.chars() {
            if letter == '\t' {
                let next = (column / self.size + 1) * self.size;
                shown.extend(std::iter::repeat_n(' ', next - column));
                column = next;
            } else {
                shown.push(letter);
                column += 1;
            }
        }
        shown
    }

    /// Position in [`Self::shown`] of a position in the line.
    pub fn to_shown(self, line: &str, offset: usize) -> usize {
        if line.contains('\t') {
            self.shown(&line[..offset]).len()
        } else {
            offset
        }
    }

    /// Position in the line that is closest to one in [`Self::shown`].
    pub fn offset_of_shown(self, line: &str, target: usize) -> usize {
        if !line.contains('\t') {
            return target;
        }
        let ends = line.char_indices().map(|(at, c)| at + c.len_utf8());
        std::iter::once(0)
            .chain(ends)
            .min_by_key(|offset| self.to_shown(line, *offset).abs_diff(target))
            .unwrap_or(0)
    }
}

pub(super) fn line_start(text: &str, offset: usize) -> usize {
    text[..offset].rfind('\n').map_or(0, |at| at + 1)
}

pub(super) fn line_end(text: &str, offset: usize) -> usize {
    text[offset..]
        .find('\n')
        .map_or(text.len(), |at| offset + at)
}

/// Where each line starts. There is always at least one.
pub(super) fn starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect()
}

pub(super) fn is_blank(line: &str) -> bool {
    line.bytes().all(|b| matches!(b, b' ' | b'\t'))
}

pub(super) fn indentation(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// Lines with some part of the selection, without the last line break. A selection that
/// ends at the start of a line does not take it.
fn touched(text: &str, selection: &Range<usize>) -> Range<usize> {
    let ends_at_start = !selection.is_empty() && text[..selection.end].ends_with('\n');
    let last = selection.end - usize::from(ends_at_start);
    line_start(text, selection.start)..line_end(text, last)
}

pub(super) fn is_multiline(text: &str, selection: &Range<usize>) -> bool {
    text[selection.clone()].contains('\n')
}

/// Changes the start of each line that the selection touches.
fn edit_lines(text: &str, selection: &Range<usize>, change: impl Fn(&str) -> String) -> Edit {
    let range = touched(text, selection);
    let mut new = String::new();
    let mut edges = [selection.start, selection.end];
    let mut from = range.start;
    for line in text[range.clone()].split('\n') {
        if from > range.start {
            new.push('\n');
        }
        let changed = change(line);
        for (edge, was) in edges.iter_mut().zip([selection.start, selection.end]) {
            if (from..=from + line.len()).contains(&was) {
                // The end of the line is what stays the same.
                let inside = (was - from + changed.len()).saturating_sub(line.len());
                *edge = range.start + new.len() + changed.floor_char_boundary(inside);
            }
        }
        new.push_str(&changed);
        from += line.len() + 1;
    }
    if selection.end > range.end {
        edges[1] = range.start + new.len() + 1;
    }
    Edit {
        range,
        text: new,
        selection: edges[0]..edges[1],
    }
}

pub(super) fn indent(text: &str, selection: &Range<usize>, indent: Indent) -> Edit {
    if is_multiline(text, selection) {
        return edit_lines(text, selection, |line| {
            if is_blank(line) {
                line.into()
            } else {
                indent.unit() + line
            }
        });
    }
    let column = indent.column(&text[line_start(text, selection.start)..selection.start]);
    let new = if indent.hard_tabs {
        "\t".into()
    } else {
        " ".repeat(indent.size - column % indent.size)
    };
    let caret = selection.start + new.len();
    Edit {
        range: selection.clone(),
        text: new,
        selection: caret..caret,
    }
}

pub(super) fn outdent(text: &str, selection: &Range<usize>, indent: Indent) -> Edit {
    edit_lines(text, selection, |line| indent.removed(line).into())
}

/// Turns the lines into comments, or back when all of them already are.
pub(super) fn toggle_comment(text: &str, selection: &Range<usize>, prefix: &str) -> Edit {
    let lines = || {
        text[touched(text, selection)]
            .split('\n')
            .filter(|line| !is_blank(line))
    };
    let commented =
        lines().next().is_some() && lines().all(|line| line.trim_start().starts_with(prefix));
    // In a column, so that the shape of the code stays.
    let at = lines().map(|line| indentation(line).len()).min();
    edit_lines(text, selection, |line| {
        if commented {
            let (space, code) = line.split_at(indentation(line).len());
            let code = code.strip_prefix(prefix).unwrap_or(code);
            return [space, code.strip_prefix(' ').unwrap_or(code)].concat();
        }
        match at {
            Some(_) if is_blank(line) => line.into(),
            at => {
                let (space, code) = line.split_at(at.unwrap_or(line.len()));
                [space, prefix, " ", code].concat()
            }
        }
    })
}

/// Swaps the lines with the one above or below. `None` at the edge of the text.
pub(super) fn move_lines(text: &str, selection: &Range<usize>, down: bool) -> Option<Edit> {
    let block = touched(text, selection);
    let shifted = |by: isize| {
        let move_by = |offset: usize| offset.saturating_add_signed(by);
        move_by(selection.start)..move_by(selection.end)
    };
    let moved = &text[block.clone()];
    if down {
        let next =
            (block.end < text.len()).then(|| block.end + 1..line_end(text, block.end + 1))?;
        let new = [&text[next.clone()], "\n", moved].concat();
        let mut selection = shifted(next.len() as isize + 1);
        selection.end = selection.end.min(block.start + new.len());
        Some(Edit {
            range: block.start..next.end,
            text: new,
            selection,
        })
    } else {
        let end = block.start.checked_sub(1)?;
        let previous = line_start(text, end)..end;
        Some(Edit {
            text: [moved, "\n", &text[previous.clone()]].concat(),
            selection: shifted(-(previous.len() as isize + 1)),
            range: previous.start..block.end,
        })
    }
}

/// A line break that keeps the indentation, one level deeper after an open bracket.
pub(super) fn new_line(text: &str, selection: &Range<usize>, indent: Indent) -> Edit {
    let before = &text[line_start(text, selection.start)..selection.start];
    let after = text[selection.end..].chars().next();
    let space = indentation(before);
    let mut new = format!("\n{space}");
    let mut caret = selection.start + new.len();
    let close = match before.trim_end().chars().next_back() {
        Some('{') => Some('}'),
        Some('(') => Some(')'),
        Some('[') => Some(']'),
        _ => None,
    };
    if close.is_some() {
        new += &indent.unit();
        caret = selection.start + new.len();
        if close == after {
            new += "\n";
            new += space;
        }
    }
    Edit {
        range: selection.clone(),
        text: new,
        selection: caret..caret,
    }
}

/// A bracket that closes a block, typed in a line without anything else, goes back one
/// level.
pub(super) fn close_bracket(
    text: &str,
    selection: &Range<usize>,
    typed: &str,
    indent: Indent,
) -> Option<Edit> {
    let start = line_start(text, selection.start);
    let before = &text[start..selection.start];
    if !matches!(typed, "}" | ")" | "]")
        || !selection.is_empty()
        || before.is_empty()
        || !is_blank(before)
    {
        return None;
    }
    let new = [indent.removed(before), typed].concat();
    let caret = start + new.len();
    Some(Edit {
        range: start..selection.end,
        text: new,
        selection: caret..caret,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACES: Indent = Indent {
        size: 4,
        hard_tabs: false,
    };
    const TABS: Indent = Indent {
        size: 4,
        hard_tabs: true,
    };

    /// Reads a text where `«` and `»` are the edges of the selection.
    fn read(marked: &str) -> (String, Range<usize>) {
        let start = marked.find('«').unwrap();
        let text = marked.replacen('«', "", 1);
        let end = text.find('»').unwrap();
        (text.replacen('»', "", 1), start..end)
    }

    fn applied(text: &str, edit: Edit) -> String {
        let mut new = text.to_owned();
        new.replace_range(edit.range, &edit.text);
        new.insert(edit.selection.end, '»');
        new.insert(edit.selection.start, '«');
        new
    }

    fn after(marked: &str, edit: impl Fn(&str, &Range<usize>) -> Edit) -> String {
        let (text, selection) = read(marked);
        applied(&text, edit(&text, &selection))
    }

    #[test]
    fn indents_to_the_next_stop() {
        let edit = |text: &str, selection: &Range<usize>| indent(text, selection, SPACES);
        assert_eq!(after("ab«»c", edit), "ab  «»c");
        assert_eq!(after("ab\n«»c", edit), "ab\n    «»c");
        assert_eq!(after("a«b»c", edit), "a   «»c");
        assert_eq!(after("a«»", |t, s| indent(t, s, TABS)), "a\t«»");
    }

    #[test]
    fn indents_every_selected_line() {
        let edit = |text: &str, selection: &Range<usize>| indent(text, selection, SPACES);
        assert_eq!(after("a«b\n\nc»d\ne", edit), "    a«b\n\n    c»d\ne");
        assert_eq!(after("«a\nb\n»c", edit), "    «a\n    b\n»c");
    }

    #[test]
    fn outdents_what_there_is() {
        let edit = |text: &str, selection: &Range<usize>| outdent(text, selection, SPACES);
        assert_eq!(after("      a«»", edit), "  a«»");
        assert_eq!(after(" «» a", edit), "«»a");
        assert_eq!(after("\ta«\n  b\nc»", edit), "a«\nb\nc»");
    }

    #[test]
    fn comments_and_back() {
        let edit = |text: &str, selection: &Range<usize>| toggle_comment(text, selection, "//");
        let code = "  a«\n\n    b»";
        let comment = "  // a«\n\n  //   b»";
        assert_eq!(after(code, edit), comment);
        assert_eq!(after(comment, edit), code);
        assert_eq!(after("//a«»", edit), "a«»");
        assert_eq!(after("«»", edit), "// «»");
        assert_eq!(after("«// a\nb»", edit), "// «// a\n// b»");
    }

    #[test]
    fn moves_whole_lines() {
        let step = |marked: &str, down: bool| {
            let (text, selection) = read(marked);
            move_lines(&text, &selection, down).map(|edit| applied(&text, edit))
        };
        assert_eq!(step("a\nb«»b\nc", true).unwrap(), "a\nc\nb«»b");
        assert_eq!(step("a\nb«»b\nc", false).unwrap(), "b«»b\na\nc");
        assert_eq!(step("«a\nb\n»c", true).unwrap(), "c\n«a\nb»");
        assert_eq!(step("a\nb«»", true), None);
        assert_eq!(step("a«»\nb", false), None);
    }

    #[test]
    fn a_new_line_keeps_the_indentation() {
        let edit = |text: &str, selection: &Range<usize>| new_line(text, selection, SPACES);
        assert_eq!(after("  a«»b", edit), "  a\n  «»b");
        assert_eq!(after("  if x { «»", edit), "  if x { \n      «»");
        assert_eq!(after("  f(«»)", edit), "  f(\n      «»\n  )");
        assert_eq!(after("  «»  a", edit), "  \n  «»  a");
        assert_eq!(after("[«»", |t, s| new_line(t, s, TABS)), "[\n\t«»");
    }

    #[test]
    fn a_closing_bracket_goes_back_one_level() {
        let typed = |marked: &str, typed: &str| {
            let (text, selection) = read(marked);
            close_bracket(&text, &selection, typed, SPACES).map(|edit| applied(&text, edit))
        };
        assert_eq!(typed("{\n    «»", "}").unwrap(), "{\n}«»");
        assert_eq!(typed("a«»", "}"), None);
        assert_eq!(typed("«»", "}"), None);
        assert_eq!(typed("    «»", "x"), None);
    }

    #[test]
    fn tabs_go_to_the_next_stop_on_screen() {
        assert_eq!(TABS.shown("a\té\t."), "a   é   .");
        let line = "a\té\t.";
        let shown: Vec<_> = [0, 1, 2, 4, 5, 6]
            .iter()
            .map(|at| TABS.to_shown(line, *at))
            .collect();
        assert_eq!(shown, [0, 1, 4, 6, 9, 10]);
        for (offset, shown) in [0, 1, 2, 4, 5, 6].into_iter().zip(shown) {
            assert_eq!(TABS.offset_of_shown(line, shown), offset);
        }
        assert_eq!(TABS.offset_of_shown("ab", 1), 1);
    }

    #[test]
    fn finds_the_lines() {
        assert_eq!(starts(""), [0]);
        assert_eq!(starts("a\n\nb"), [0, 2, 3]);
        assert_eq!((line_start("a\nbc", 3), line_end("a\nbc\n", 2)), (2, 4));
    }
}
