use gpui::SharedString;

/// With more edits than this the texts have little in common, and looking for the
/// shortest answer would take too long.
const MAX_EDITS: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Same,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub kind: Kind,
    /// Number of the line in each text, from 1.
    pub before: Option<usize>,
    pub after: Option<usize>,
    pub text: SharedString,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Part {
    Line(Line),
    /// How many unchanged lines are not shown.
    Skipped(usize),
}

/// Every line of both texts, with what happened to it.
pub(super) fn compare(before: &str, after: &str) -> Vec<Line> {
    let before: Vec<_> = before.lines().collect();
    let after: Vec<_> = after.lines().collect();
    let start = before
        .iter()
        .zip(&after)
        .take_while(|(before, after)| before == after)
        .count();
    let end = before[start..]
        .iter()
        .rev()
        .zip(after[start..].iter().rev())
        .take_while(|(before, after)| before == after)
        .count();
    let changed = edits(
        &before[start..before.len() - end],
        &after[start..after.len() - end],
    );
    let same = |count| std::iter::repeat_n(Kind::Same, count);

    let (mut old, mut new) = (0, 0);
    same(start)
        .chain(changed)
        .chain(same(end))
        .map(|kind| {
            let text = if kind == Kind::Added {
                after[new]
            } else {
                before[old]
            };
            if kind != Kind::Added {
                old += 1;
            }
            if kind != Kind::Removed {
                new += 1;
            }
            Line {
                kind,
                before: (kind != Kind::Added).then_some(old),
                after: (kind != Kind::Removed).then_some(new),
                text: SharedString::from(text.to_owned()),
            }
        })
        .collect()
}

/// The fewest edits that turn one text into the other, with the algorithm of Eugene
/// Myers, "An O(ND) Difference Algorithm and Its Variations".
fn edits(before: &[&str], after: &[&str]) -> Vec<Kind> {
    let (rows, columns) = (before.len(), after.len());
    let limit = (rows + columns).min(MAX_EDITS);
    // How far each diagonal got. The diagonal `k` is at `k + limit + 1`.
    let mut reach = vec![0; 2 * limit + 3];
    let mut trace: Vec<Vec<usize>> = Vec::new();
    for edit in 0..=limit {
        // Only these diagonals can have changed.
        trace.push(reach[limit + 1 - edit..=limit + 1 + edit].to_vec());
        for at in (limit + 1 - edit..=limit + 1 + edit).step_by(2) {
            let adds =
                at == limit + 1 - edit || (at != limit + 1 + edit && reach[at - 1] < reach[at + 1]);
            let mut old = if adds {
                reach[at + 1]
            } else {
                reach[at - 1] + 1
            };
            let mut new = old + limit + 1 - at;
            while old < rows && new < columns && before[old] == after[new] {
                old += 1;
                new += 1;
            }
            reach[at] = old;
            if old >= rows && new >= columns {
                return walk_back(&trace, rows, columns);
            }
        }
    }
    let mut kinds = vec![Kind::Removed; rows];
    kinds.resize(rows + columns, Kind::Added);
    kinds
}

fn walk_back(trace: &[Vec<usize>], rows: usize, columns: usize) -> Vec<Kind> {
    let mut kinds = Vec::with_capacity(rows + columns);
    let (mut old, mut new) = (rows as isize, columns as isize);
    for (edit, reach) in trace.iter().enumerate().skip(1).rev() {
        let edit = edit as isize;
        // Before this edit, only the inner diagonals had been reached.
        let reached = |diagonal: isize| reach[(diagonal + edit) as usize] as isize;
        let diagonal = old - new;
        let adds = diagonal == -edit
            || (diagonal != edit && reached(diagonal - 1) < reached(diagonal + 1));
        let from = if adds { diagonal + 1 } else { diagonal - 1 };
        let start = reached(from);
        let after_edit = if adds { start } else { start + 1 };
        kinds.extend(std::iter::repeat_n(Kind::Same, (old - after_edit) as usize));
        kinds.push(if adds { Kind::Added } else { Kind::Removed });
        old = start;
        new = start - from;
    }
    kinds.extend(std::iter::repeat_n(Kind::Same, old as usize));
    kinds.reverse();
    kinds
}

/// Leaves out the unchanged lines that are far from a change.
pub(super) fn shorten(lines: Vec<Line>, context: usize) -> Vec<Part> {
    let mut near = vec![false; lines.len()];
    let mut shown_until = 0;
    for (index, line) in lines.iter().enumerate() {
        if line.kind != Kind::Same {
            let from = index.saturating_sub(context).max(shown_until);
            shown_until = (index + 1).saturating_add(context).min(lines.len());
            near[from.min(shown_until)..shown_until].fill(true);
        }
    }
    let mut parts = Vec::new();
    let mut hidden = Vec::new();
    for (line, near) in lines.into_iter().zip(near) {
        if near {
            skip(&mut parts, &mut hidden);
            parts.push(Part::Line(line));
        } else {
            hidden.push(line);
        }
    }
    skip(&mut parts, &mut hidden);
    parts
}

/// The notice takes a line, so a single line is shown instead.
fn skip(parts: &mut Vec<Part>, hidden: &mut Vec<Line>) {
    match hidden.len() {
        0 => {}
        1 => parts.extend(hidden.pop().map(Part::Line)),
        count => {
            hidden.clear();
            parts.push(Part::Skipped(count));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(before: &str, after: &str) -> String {
        compare(before, after)
            .iter()
            .map(|line| {
                let sign = match line.kind {
                    Kind::Same => ' ',
                    Kind::Added => '+',
                    Kind::Removed => '-',
                };
                format!("{sign}{}", line.text)
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn finds_what_changed() {
        assert_eq!(show("a\nb\nc", "a\nx\nc"), " a|-b|+x| c");
        assert_eq!(show("a\nc", "a\nb\nc\nd"), " a|+b| c|+d");
        assert_eq!(show("a\nb\nc", "b"), "-a| b|-c");
        assert_eq!(show("", "a\nb"), "+a|+b");
        assert_eq!(show("a", ""), "-a");
        assert_eq!(show("a\nb", "a\nb\n"), " a| b");
        assert_eq!(show("", ""), "");
        assert_eq!(
            show("a\nb\nc\na\nb\nb\na", "c\nb\na\nb\na\nc"),
            "-a|-b| c|+b| a| b|-b| a|+c"
        );
    }

    #[test]
    fn numbers_the_lines_of_each_text() {
        let numbers: Vec<_> = compare("a\nb\nc", "a\nx\ny\nc")
            .iter()
            .map(|line| (line.before, line.after))
            .collect();
        assert_eq!(
            numbers,
            [
                (Some(1), Some(1)),
                (Some(2), None),
                (None, Some(2)),
                (None, Some(3)),
                (Some(3), Some(4)),
            ]
        );
    }

    /// Goes through many small texts: each side must come back whole, with as few
    /// changes as the longest common subsequence allows.
    #[test]
    fn is_complete_and_short_for_any_text() {
        let texts: Vec<Vec<&str>> = (0..=5)
            .flat_map(|length| {
                (0..3_usize.pow(length)).map(move |mut seed| {
                    (0..length)
                        .map(|_| {
                            let letter = ["a", "b", "c"][seed % 3];
                            seed /= 3;
                            letter
                        })
                        .collect()
                })
            })
            .collect();
        for before in texts.iter().step_by(3) {
            for after in texts.iter().step_by(2) {
                let lines = compare(&before.join("\n"), &after.join("\n"));
                let side = |left_out| {
                    lines
                        .iter()
                        .filter(move |line| line.kind != left_out)
                        .map(|line| line.text.as_ref())
                        .collect::<Vec<_>>()
                };
                assert_eq!(&side(Kind::Added), before);
                assert_eq!(&side(Kind::Removed), after);
                let same = lines.iter().filter(|line| line.kind == Kind::Same).count();
                assert_eq!(same, common(before, after), "{before:?} {after:?}");
            }
        }
    }

    fn common(before: &[&str], after: &[&str]) -> usize {
        match (before, after) {
            ([], _) | (_, []) => 0,
            ([a, before @ ..], [b, after @ ..]) if a == b => 1 + common(before, after),
            ([_, rest @ ..], [_, others @ ..]) => common(rest, after).max(common(before, others)),
        }
    }

    #[test]
    fn gives_up_on_texts_with_nothing_in_common() {
        let text = |letter: &str| {
            (0..3000)
                .map(|line| format!("{letter}{line}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let lines = compare(&text("a"), &text("b"));
        assert_eq!(lines.len(), 6000);
        assert!(lines[..3000].iter().all(|line| line.kind == Kind::Removed));
    }

    #[test]
    fn leaves_out_lines_far_from_a_change() {
        let before: Vec<_> = (1..=20).map(|line| line.to_string()).collect();
        let mut after = before.clone();
        after[9] = "ten".into();
        after[15] = "sixteen".into();
        let shown = |context| {
            shorten(compare(&before.join("\n"), &after.join("\n")), context)
                .iter()
                .map(|part| match part {
                    Part::Line(line) => line.text.to_string(),
                    Part::Skipped(count) => format!("({count})"),
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(shown(1), "(8) 9 10 ten 11 (3) 15 16 sixteen 17 (3)");
        assert_eq!(
            shown(2),
            "(7) 8 9 10 ten 11 12 13 14 15 16 sixteen 17 18 (2)"
        );
        assert_eq!(shown(0), "(9) 10 ten (5) 16 sixteen (4)");
        assert_eq!(shown(usize::MAX).split(' ').count(), 22);
        assert_eq!(shorten(compare("a\nb", "a\nb"), 3), [Part::Skipped(2)]);
    }
}
