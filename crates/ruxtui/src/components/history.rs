use std::ops::Range;

use gpui::SharedString;
use unicode_segmentation::UnicodeSegmentation;

const MAX_STEPS: usize = 200;

/// Text and selection at one moment.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Snapshot {
    pub(super) value: SharedString,
    pub(super) selection: Range<usize>,
    pub(super) selection_reversed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum EditKind {
    Typing,
    Deleting,
    Replacing,
}

/// Undo and redo steps of a text field. A word typed in one go, or a run of deleted
/// characters, is a single step.
#[derive(Default)]
pub(super) struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Kind of the last step and where it left the caret, while it can still grow.
    open_step: Option<(EditKind, usize)>,
}

impl History {
    /// Ends the current step, so that the next edit starts another.
    pub(super) fn close_step(&mut self) {
        self.open_step = None;
    }

    /// Records that `range` of `before` is about to become `text`. `composing` is true
    /// while an input method replaces its own pending text.
    pub(super) fn record(
        &mut self,
        before: Snapshot,
        range: &Range<usize>,
        text: &str,
        composing: bool,
    ) {
        let kind = match text.graphemes(true).take(2).count() {
            0 if !composing => EditKind::Deleting,
            0 | 1 => EditKind::Typing,
            _ if composing => EditKind::Typing,
            _ => EditKind::Replacing,
        };
        let joins = self.open_step.is_some_and(|(open_kind, caret)| {
            let starts_word = before.value[..range.start].ends_with(char::is_whitespace)
                && !text.starts_with(char::is_whitespace);
            composing
                || open_kind == kind
                    && match kind {
                        EditKind::Typing => *range == (caret..caret) && !starts_word,
                        EditKind::Deleting => range.start == caret || range.end == caret,
                        EditKind::Replacing => false,
                    }
        });
        if !joins {
            if self.undo.len() == MAX_STEPS {
                self.undo.remove(0);
            }
            self.undo.push(before);
        }
        self.redo.clear();
        self.open_step = Some((kind, range.start + text.len()));
    }

    /// Returns what to restore, or `None` if there is nothing to undo.
    pub(super) fn undo(&mut self, current: Snapshot) -> Option<Snapshot> {
        self.close_step();
        travel(&mut self.undo, &mut self.redo, current)
    }

    /// Returns what to restore, or `None` if there is nothing to redo.
    pub(super) fn redo(&mut self, current: Snapshot) -> Option<Snapshot> {
        self.close_step();
        travel(&mut self.redo, &mut self.undo, current)
    }
}

fn travel(from: &mut Vec<Snapshot>, to: &mut Vec<Snapshot>, current: Snapshot) -> Option<Snapshot> {
    // An input method that cancels leaves a step that changed nothing.
    let target = std::iter::from_fn(|| from.pop()).find(|step| step.value != current.value)?;
    to.push(current);
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(value: &str) -> Snapshot {
        Snapshot {
            value: value.to_string().into(),
            selection: value.len()..value.len(),
            selection_reversed: false,
        }
    }

    #[test]
    fn forgets_the_oldest_steps() {
        let mut history = History::default();
        for step in 0..MAX_STEPS + 5 {
            history.record(snapshot(&step.to_string()), &(0..0), "pasted", false);
        }
        let mut current = snapshot("end");
        let mut steps = 0;
        while let Some(previous) = history.undo(current.clone()) {
            current = previous;
            steps += 1;
        }
        assert_eq!(steps, MAX_STEPS);
        assert_eq!(current.value, "5");
    }

    #[test]
    fn a_cancelled_composition_is_not_a_step() {
        let mut history = History::default();
        history.record(snapshot("a"), &(1..1), "n", false);
        history.record(snapshot("an"), &(1..2), "", true);
        assert_eq!(history.undo(snapshot("a")), None);
        assert_eq!(history.redo(snapshot("a")), None);
    }
}
