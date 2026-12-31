use gpui::{Axis, SharedString};

/// Side of a group of a [`Dock`](super::Dock).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockSide {
    /// Another tab of the group.
    Center,
    /// A new group on the left.
    Left,
    /// A new group on the right.
    Right,
    /// A new group above.
    Top,
    /// A new group below.
    Bottom,
}

/// Where the panels of a [`Dock`](super::Dock) are: groups of tabs, side by side and
/// stacked. It names the panels by their ids.
///
/// It is plain data, so that an application can save it and open with the same layout.
///
/// ```
/// # use ruxtui::DockLayout;
/// let layout = DockLayout::row([
///     (25., DockLayout::tabs(["files", "search"])),
///     (75., DockLayout::column([
///         (70., DockLayout::tabs(["editor"])),
///         (30., DockLayout::tabs(["terminal"])),
///     ])),
/// ]);
/// assert_eq!(layout.panels(), ["files", "search", "editor", "terminal"]);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum DockLayout {
    /// Panels that share a place. One is on screen, and the others are tabs.
    Tabs {
        /// Ids of the panels, in the order of the tabs.
        panels: Vec<SharedString>,
        /// Position of the panel on screen.
        selected: usize,
    },
    /// Layouts with edges that the user moves.
    Split {
        /// Whether they are side by side or stacked.
        axis: Axis,
        /// Each one with its size, as a percentage.
        parts: Vec<(f32, DockLayout)>,
    },
}

impl DockLayout {
    /// Creates a group of tabs that shows the first panel.
    pub fn tabs<T: Into<SharedString>>(panels: impl IntoIterator<Item = T>) -> Self {
        Self::Tabs {
            panels: panels.into_iter().map(Into::into).collect(),
            selected: 0,
        }
    }

    /// Puts layouts side by side, each with its width as a percentage.
    pub fn row(parts: impl IntoIterator<Item = (f32, Self)>) -> Self {
        Self::Split {
            axis: Axis::Horizontal,
            parts: parts.into_iter().collect(),
        }
    }

    /// Stacks layouts, each with its height as a percentage.
    pub fn column(parts: impl IntoIterator<Item = (f32, Self)>) -> Self {
        Self::Split {
            axis: Axis::Vertical,
            parts: parts.into_iter().collect(),
        }
    }

    /// Ids of all the panels.
    pub fn panels(&self) -> Vec<SharedString> {
        match self {
            Self::Tabs { panels, .. } => panels.clone(),
            Self::Split { parts, .. } => parts.iter().flat_map(|(_, part)| part.panels()).collect(),
        }
    }

    /// Whether the panel is open.
    pub fn contains(&self, panel: &str) -> bool {
        self.group_of(panel).is_some()
    }

    /// Shows a panel. One that is not open becomes a tab of the first group.
    pub fn open(&mut self, panel: impl Into<SharedString>) {
        let panel = panel.into();
        let group = self.group_of(&panel);
        let Some((panels, selected)) = self.group_mut(group.unwrap_or(0)) else {
            // A split without parts.
            *self = Self::tabs([panel]);
            return;
        };
        if let Some(position) = panels.iter().position(|id| *id == panel) {
            *selected = position;
        } else {
            panels.push(panel);
            *selected = panels.len() - 1;
        }
    }

    /// Takes a panel out. A group without panels goes away, and its neighbors take the
    /// space.
    pub fn close(&mut self, panel: &str) {
        self.take(panel);
        self.tidy();
    }

    /// Moves a panel to a group, or to a new one beside it. The groups count from 0, in the
    /// order of [`panels`](Self::panels).
    pub fn move_panel(&mut self, panel: &str, group: usize, side: DockSide) {
        if !self.contains(panel) || self.group_mut(group).is_none() {
            return;
        }
        if side == DockSide::Center && self.group_of(panel) == Some(group) {
            return self.open(panel.to_owned());
        }
        // The group stays until the end even without panels, so that the numbers of the
        // others do not change.
        self.take(panel);
        let panel = SharedString::from(panel.to_owned());
        if let Some(target) = self.nth(&mut { group }) {
            target.receive(panel, side);
        }
        self.tidy();
    }

    fn receive(&mut self, panel: SharedString, side: DockSide) {
        let (axis, first) = match side {
            DockSide::Center => {
                if let Self::Tabs { panels, selected } = self {
                    panels.push(panel);
                    *selected = panels.len() - 1;
                }
                return;
            }
            DockSide::Left => (Axis::Horizontal, true),
            DockSide::Right => (Axis::Horizontal, false),
            DockSide::Top => (Axis::Vertical, true),
            DockSide::Bottom => (Axis::Vertical, false),
        };
        let old = std::mem::replace(self, Self::tabs([""; 0]));
        let mut parts = vec![(50., old), (50., Self::tabs([panel]))];
        if first {
            parts.reverse();
        }
        *self = Self::Split { axis, parts };
    }

    pub(super) fn group_of(&self, panel: &str) -> Option<usize> {
        let mut groups = Vec::new();
        self.collect_groups(&mut groups);
        groups
            .iter()
            .position(|panels| panels.iter().any(|id| id == panel))
    }

    pub(super) fn group_count(&self) -> usize {
        let mut groups = Vec::new();
        self.collect_groups(&mut groups);
        groups.len()
    }

    fn collect_groups<'a>(&'a self, groups: &mut Vec<&'a [SharedString]>) {
        match self {
            Self::Tabs { panels, .. } => groups.push(panels),
            Self::Split { parts, .. } => {
                for (_, part) in parts {
                    part.collect_groups(groups);
                }
            }
        }
    }

    fn nth(&mut self, left: &mut usize) -> Option<&mut Self> {
        match self {
            Self::Tabs { .. } if *left == 0 => Some(self),
            Self::Tabs { .. } => {
                *left -= 1;
                None
            }
            Self::Split { parts, .. } => parts.iter_mut().find_map(|(_, part)| part.nth(left)),
        }
    }

    pub(super) fn group_mut(
        &mut self,
        group: usize,
    ) -> Option<(&mut Vec<SharedString>, &mut usize)> {
        match self.nth(&mut { group })? {
            Self::Tabs { panels, selected } => Some((panels, selected)),
            Self::Split { .. } => None,
        }
    }

    /// Puts a panel in the place of another one of its group.
    pub(super) fn reorder(&mut self, group: usize, panel: &str, place: &str) {
        let Some((panels, selected)) = self.group_mut(group) else {
            return;
        };
        let position = |id: &str| panels.iter().position(|other| other == id);
        if let (Some(from), Some(to)) = (position(panel), position(place)) {
            let open = panels.get(*selected).cloned();
            let moved = panels.remove(from);
            panels.insert(to, moved);
            *selected = panels
                .iter()
                .position(|id| Some(id) == open.as_ref())
                .unwrap_or(0);
        }
    }

    /// Changes the sizes of the split at a path of positions.
    pub(super) fn resize(&mut self, path: &[usize], sizes: &[f32]) {
        let Self::Split { parts, .. } = self else {
            return;
        };
        match path.split_first() {
            Some((first, rest)) => {
                if let Some((_, part)) = parts.get_mut(*first) {
                    part.resize(rest, sizes);
                }
            }
            None => {
                for ((size, _), new) in parts.iter_mut().zip(sizes) {
                    *size = *new;
                }
            }
        }
    }

    fn take(&mut self, panel: &str) {
        match self {
            Self::Tabs { panels, selected } => {
                let Some(position) = panels.iter().position(|id| id == panel) else {
                    return;
                };
                panels.remove(position);
                if position < *selected {
                    *selected -= 1;
                }
                *selected = (*selected).min(panels.len().saturating_sub(1));
            }
            Self::Split { parts, .. } => {
                for (_, part) in parts {
                    part.take(panel);
                }
            }
        }
    }

    /// Takes out empty groups, splits of one part, and splits inside one of the same
    /// direction.
    fn tidy(&mut self) {
        let Self::Split { axis, parts } = self else {
            return;
        };
        let mut tidied = Vec::new();
        for (size, mut part) in std::mem::take(parts) {
            part.tidy();
            match part {
                Self::Tabs { ref panels, .. } if panels.is_empty() => {}
                Self::Split {
                    axis: inner,
                    parts: inside,
                } if inner == *axis => {
                    let total: f32 = inside.iter().map(|(size, _)| size).sum();
                    tidied.extend(
                        inside
                            .into_iter()
                            .map(|(share, part)| (size * share / total.max(f32::EPSILON), part)),
                    );
                }
                part => tidied.push((size, part)),
            }
        }
        if tidied.len() < 2 {
            *self = tidied
                .pop()
                .map_or_else(|| Self::tabs([""; 0]), |(_, part)| part);
            return;
        }
        let total: f32 = tidied.iter().map(|(size, _)| size).sum();
        if total > 0. {
            for (size, _) in &mut tidied {
                *size *= 100. / total;
            }
        }
        *parts = tidied;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> DockLayout {
        DockLayout::row([
            (20., DockLayout::tabs(["files", "search"])),
            (
                80.,
                DockLayout::column([
                    (75., DockLayout::tabs(["code"])),
                    (25., DockLayout::tabs(["terminal"])),
                ]),
            ),
        ])
    }

    #[test]
    fn opens_a_panel() {
        let mut layout = editor();
        layout.open("search");
        assert_eq!(layout.group_mut(0).map(|(_, selected)| *selected), Some(1));
        layout.open("help");
        assert_eq!(
            layout.panels(),
            ["files", "search", "help", "code", "terminal"]
        );
        let mut empty = DockLayout::row([]);
        empty.open("files");
        assert_eq!(empty, DockLayout::tabs(["files"]));
    }

    #[test]
    fn the_neighbors_take_the_space_of_a_closed_group() {
        let mut layout = editor();
        layout.close("code");
        assert_eq!(
            layout,
            DockLayout::row([
                (20., DockLayout::tabs(["files", "search"])),
                (80., DockLayout::tabs(["terminal"])),
            ])
        );
        layout.close("nothing");
        layout.close("files");
        layout.close("search");
        assert_eq!(layout, DockLayout::tabs(["terminal"]));
        layout.close("terminal");
        assert!(layout.panels().is_empty());
        assert!(!layout.contains("terminal"));
    }

    #[test]
    fn closing_keeps_the_panel_on_screen() {
        let mut layout = DockLayout::tabs(["a", "b", "c"]);
        layout.open("c");
        layout.close("a");
        assert_eq!(layout.group_mut(0).map(|(_, selected)| *selected), Some(1));
        layout.close("c");
        assert_eq!(layout.group_mut(0).map(|(_, selected)| *selected), Some(0));
    }

    #[test]
    fn moves_a_panel_to_another_group() {
        let mut layout = editor();
        // Its own group goes away, and the one it goes to comes after it.
        layout.move_panel("code", 2, DockSide::Center);
        assert_eq!(
            layout,
            DockLayout::row([
                (20., DockLayout::tabs(["files", "search"])),
                (
                    80.,
                    DockLayout::Tabs {
                        panels: vec!["terminal".into(), "code".into()],
                        selected: 1,
                    }
                ),
            ])
        );
    }

    #[test]
    fn splits_a_group() {
        let mut layout = editor();
        layout.move_panel("search", 0, DockSide::Right);
        // Side by side with the others, not inside a new split.
        assert_eq!(
            layout,
            DockLayout::row([
                (10., DockLayout::tabs(["files"])),
                (10., DockLayout::tabs(["search"])),
                (
                    80.,
                    DockLayout::column([
                        (75., DockLayout::tabs(["code"])),
                        (25., DockLayout::tabs(["terminal"])),
                    ])
                ),
            ])
        );
        layout.move_panel("search", 0, DockSide::Top);
        assert_eq!(layout.panels(), ["search", "files", "code", "terminal"]);
        assert_eq!(layout.group_count(), 4);
    }

    #[test]
    fn a_move_to_the_same_place_changes_nothing() {
        for (panel, group, side) in [
            ("code", 1, DockSide::Left),
            ("code", 1, DockSide::Center),
            ("files", 0, DockSide::Center),
            ("other", 0, DockSide::Left),
            ("files", 9, DockSide::Left),
        ] {
            let mut layout = editor();
            layout.move_panel(panel, group, side);
            assert_eq!(layout, editor(), "{panel} {side:?}");
        }
    }

    #[test]
    fn resizes_the_split_at_a_path() {
        let mut layout = editor();
        layout.resize(&[1], &[60., 40.]);
        layout.resize(&[], &[30., 70.]);
        layout.resize(&[0], &[1., 99.]);
        layout.resize(&[7], &[1., 99.]);
        let DockLayout::Split { parts, .. } = &layout else {
            panic!("a split");
        };
        assert_eq!(parts[0].0, 30.);
        assert!(matches!(&parts[1].1, DockLayout::Split { parts, .. } if parts[0].0 == 60.));
    }
}
