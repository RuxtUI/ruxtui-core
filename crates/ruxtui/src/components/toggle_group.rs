use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window,
    div, prelude::*,
};

use super::{Toggle, ToggleVariant, focus};
use crate::tokens::{ControlSize, space};

/// Row of related [`Toggle`]s, such as the text styles of an editor.
///
/// Tab stops once in the group, at the first pressed item. The arrows, Home and End
/// move through the items without pressing them. Each [`Toggle`] keeps its own
/// value, so the caller decides whether one or many can be pressed.
///
/// ```
/// # use ruxtui::{IconName, Toggle, ToggleGroup};
/// ToggleGroup::new("style", "Text style").items([
///     Toggle::icon_only("bold", "Bold", IconName::LetterB).pressed(true),
///     Toggle::icon_only("italic", "Italic", IconName::Italic),
/// ]);
/// ```
#[derive(IntoElement)]
pub struct ToggleGroup {
    id: ElementId,
    label: SharedString,
    items: Vec<Toggle>,
    variant: ToggleVariant,
    size: ControlSize,
    disabled: bool,
}

impl ToggleGroup {
    /// Creates an empty group. Screen readers announce `label`. The `id` must be
    /// unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: Vec::new(),
            variant: ToggleVariant::default(),
            size: ControlSize::default(),
            disabled: false,
        }
    }

    /// Sets the items. Their `id`s only need to be unique in the group.
    pub fn items(mut self, items: impl IntoIterator<Item = Toggle>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    /// Sets the appearance of every item.
    pub fn variant(mut self, variant: ToggleVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the size of every item.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Disables every item.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for ToggleGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        for item in &mut self.items {
            item.variant = self.variant;
            item.size = self.size;
            item.disabled |= self.disabled;
        }
        let enabled = || self.items.iter().filter(|item| !item.disabled);
        let handles = focus::roving(
            enabled().map(|item| (self.id.clone(), item.id.to_string()).into()),
            enabled().position(|item| item.pressed).unwrap_or(0),
            window,
            cx,
        );
        let items = self.items.iter_mut().filter(|item| !item.disabled);
        for (item, handle) in items.zip(&handles) {
            item.focus = Some(handle.clone());
        }

        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .flex()
            .items_center()
            .gap(space::SM)
            .on_key_down(move |event, window, cx| {
                focus::rove(&handles, event, window, cx);
            })
            .children(self.items)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::components::testing::{draw, measure, press};

    /// Opens a group where the last of the four items is disabled.
    fn open(
        cx: &mut TestAppContext,
        pressed: usize,
        disabled: bool,
    ) -> (Rc<RefCell<Vec<usize>>>, &mut VisualTestContext) {
        let presses = Rc::new(RefCell::new(Vec::new()));
        let log = presses.clone();
        let cx = draw(cx, move || {
            ToggleGroup::new("style", "Text style")
                .size(ControlSize::Sm)
                .variant(ToggleVariant::Outline)
                .disabled(disabled)
                .items((0..4).map(|index| {
                    let log = log.clone();
                    Toggle::icon_only(index, "Item", crate::IconName::LetterB)
                        .pressed(index == pressed)
                        .disabled(index == 3)
                        .on_change(move |_, _, _| log.borrow_mut().push(index))
                }))
        });
        (presses, cx)
    }

    #[gpui::test]
    fn gives_its_size_to_the_items(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, 0, false);
        assert_eq!(measure(cx), (4. * 28. + 3. * 8., 28.));
    }

    #[gpui::test]
    fn arrows_skip_disabled_items(cx: &mut TestAppContext) {
        let (presses, cx) = open(cx, 1, false);
        press(cx, "tab space right space right space left enter");
        assert_eq!(*presses.borrow(), [1, 2, 0, 2]);
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let (presses, cx) = open(cx, 1, true);
        press(cx, "tab right space");
        assert!(presses.borrow().is_empty());
    }
}
