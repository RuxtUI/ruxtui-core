use std::rc::Rc;

use gpui::{
    App, CursorStyle, ElementId, FocusHandle, IntoElement, KeyDownEvent, ParentElement, RenderOnce,
    Role, SharedString, Styled, Window, div, prelude::*, px, rems,
};

use super::{Icon, IconName, focus};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

/// Height of a chip, in rem. The button that removes it is a square of the same side.
const HEIGHT: f32 = 1.5;
const ICON: f32 = 0.75;

type RemoveHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// One entry of a [`ChipGroup`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    label: SharedString,
    icon: Option<IconName>,
}

impl Chip {
    /// Creates a chip.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
        }
    }

    /// Shows an icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl<T: Into<SharedString>> From<T> for Chip {
    fn from(label: T) -> Self {
        Self::new(label)
    }
}

/// Short entries that the user can remove, such as filters or the people of a message.
///
/// It is controlled: the caller keeps the entries and takes one out in
/// [`on_remove`](Self::on_remove). Without that, the chips only show.
///
/// Tab stops once in the group and the arrows move between the chips. Enter, Space,
/// Delete and Backspace remove the one with the focus, which goes to its neighbor.
///
/// ```
/// # use ruxtui::{Chip, ChipGroup, IconName};
/// ChipGroup::new("filters", "Filters")
///     .chips(["Open", "Assigned to me"])
///     .chip(Chip::new("Ana").icon(IconName::User))
///     .on_remove(|index, _window, _cx| println!("{index}"));
/// ```
#[derive(IntoElement)]
pub struct ChipGroup {
    id: ElementId,
    label: SharedString,
    chips: Vec<Chip>,
    disabled: bool,
    on_remove: Option<RemoveHandler>,
}

impl ChipGroup {
    /// Creates an empty group. Screen readers announce `label`. The `id` must be unique
    /// in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            chips: Vec::new(),
            disabled: false,
            on_remove: None,
        }
    }

    /// Adds a chip.
    pub fn chip(mut self, chip: impl Into<Chip>) -> Self {
        self.chips.push(chip.into());
        self
    }

    /// Adds several chips.
    pub fn chips(mut self, chips: impl IntoIterator<Item = impl Into<Chip>>) -> Self {
        self.chips.extend(chips.into_iter().map(Into::into));
        self
    }

    /// When disabled, no chip can be removed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the position of the chip that the user wants to remove.
    pub fn on_remove(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }
}

#[derive(Clone)]
struct Remover {
    handles: Rc<[FocusHandle]>,
    on_remove: RemoveHandler,
}

impl Remover {
    fn remove(&self, index: usize, window: &mut Window, cx: &mut App) {
        // The next chip takes this position and its focus. The last one has no next.
        let last = self.handles.len() - 1;
        let neighbor = if index == last {
            index.checked_sub(1)
        } else {
            Some(index)
        };
        if let Some(neighbor) = neighbor {
            window.focus(&self.handles[neighbor], cx);
        }
        (self.on_remove)(&index, window, cx);
    }

    fn on_key_down(&self, index: usize, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let keystroke = &event.keystroke;
        if matches!(keystroke.key.as_str(), "delete" | "backspace")
            && !keystroke.modifiers.modified()
        {
            self.remove(index, window, cx);
            focus::reveal(window, cx);
            cx.stop_propagation();
            return;
        }
        focus::rove(&self.handles, event, window, cx);
    }
}

impl RenderOnce for ChipGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let can_remove = !self.disabled;
        let remover = self.on_remove.map(|on_remove| {
            let ids = (0..self.chips.len())
                .map(|index| ElementId::from((self.id.clone(), index.to_string())));
            Remover {
                handles: focus::roving(ids.collect::<Vec<_>>(), 0, window, cx).into(),
                on_remove,
            }
        });
        let theme = cx.theme();
        let colors = &theme.colors;
        let radius = theme.radius_sm();
        let hover = colors.foreground;
        let chips = self.chips.into_iter().enumerate().map(|(index, chip)| {
            let button = remover.clone().map(|remover| {
                let handle = remover.handles[index].clone();
                let visible = can_remove && focus::is_visible(&handle, window);
                div()
                    .id(("remove", index))
                    .debug_selector(move || format!("ruxtui-chip-remove-{index}"))
                    .role(Role::Button)
                    .aria_label(format!("Remove {}", chip.label))
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(rems(HEIGHT))
                    .rounded(radius)
                    .text_color(colors.muted_foreground)
                    .when(visible, |this| {
                        this.child(focus::inner_ring(colors.ring).inset_0().rounded(radius))
                    })
                    .child(Icon::new(IconName::X).size(rems(ICON)))
                    .map(|this| {
                        if !can_remove {
                            return this.cursor(CursorStyle::OperationNotAllowed);
                        }
                        let keys = remover.clone();
                        focus::track(this, &handle, cx)
                            .cursor_pointer()
                            .hover(|style| style.text_color(hover))
                            .on_key_down(move |event, window, cx| {
                                keys.on_key_down(index, event, window, cx);
                            })
                            .on_click(move |_, window, cx| remover.remove(index, window, cx))
                    })
            });
            div()
                .id(index)
                .debug_selector(move || format!("ruxtui-chip-{index}"))
                .role(Role::ListItem)
                .aria_label(chip.label.clone())
                .flex()
                .items_center()
                .gap(space::XS)
                .min_w_0()
                .h(rems(HEIGHT))
                .pl(space::SM)
                .when(button.is_none(), |this| this.pr(space::SM))
                .rounded(radius)
                .bg(colors.muted)
                .text_color(colors.foreground)
                .text_token(text::XS)
                .font_weight(weight::MEDIUM)
                .children(chip.icon.map(|icon| Icon::new(icon).size(rems(ICON))))
                .child(div().min_w_0().truncate().child(chip.label))
                .children(button)
        });

        div()
            .id(self.id)
            .role(Role::List)
            .aria_label(self.label)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .children(chips)
            .when(self.disabled, |this| this.opacity(0.5))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::{
        Theme,
        components::testing::{click, draw, press, size_of},
    };

    type Entries = Rc<RefCell<Vec<&'static str>>>;

    fn open(cx: &mut TestAppContext, disabled: bool) -> (Entries, &mut VisualTestContext) {
        let entries = Entries::new(RefCell::new(vec!["Ana", "Leo", "Mia", "Rui"]));
        let shown = entries.clone();
        let cx = draw(cx, move || {
            let kept = shown.clone();
            ChipGroup::new("people", "People")
                .chips(shown.borrow().iter().copied())
                .disabled(disabled)
                .on_remove(move |index, window, _| {
                    kept.borrow_mut().remove(*index);
                    window.refresh();
                })
        });
        (entries, cx)
    }

    #[gpui::test]
    fn a_click_removes_a_chip(cx: &mut TestAppContext) {
        let (entries, cx) = open(cx, false);
        click(cx, "ruxtui-chip-remove-1");
        assert_eq!(*entries.borrow(), ["Ana", "Mia", "Rui"]);
        click(cx, "ruxtui-chip-2");
        assert_eq!(entries.borrow().len(), 3);
    }

    #[gpui::test]
    fn the_keyboard_removes_and_keeps_its_place(cx: &mut TestAppContext) {
        let (entries, cx) = open(cx, false);
        press(cx, "tab right delete");
        assert_eq!(*entries.borrow(), ["Ana", "Mia", "Rui"]);
        // Now on Mia, which took the place of Leo.
        press(cx, "enter");
        assert_eq!(*entries.borrow(), ["Ana", "Rui"]);
        // Rui is the last one, so the focus goes back to Ana.
        press(cx, "ctrl-backspace backspace space");
        assert!(entries.borrow().is_empty());
    }

    #[gpui::test]
    fn cannot_remove_while_disabled(cx: &mut TestAppContext) {
        let (entries, cx) = open(cx, true);
        click(cx, "ruxtui-chip-remove-0");
        press(cx, "tab delete");
        assert_eq!(entries.borrow().len(), 4);
    }

    #[gpui::test]
    fn chips_only_show_without_a_handler(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            ChipGroup::new("tags", "Tags").chip(Chip::new("Rust").icon(IconName::Code))
        });
        cx.update(|_, cx| Theme::dark().apply(cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("ruxtui-chip-remove-0").is_none());
        assert_eq!(size_of(cx, "ruxtui-chip-0").1, 24.);
    }

    #[gpui::test]
    fn a_long_chip_fits_its_container(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(120.)).child(
                ChipGroup::new("tags", "Tags")
                    .chip("A label much longer than the space it has")
                    .on_remove(|_, _, _| {}),
            )
        });
        assert_eq!(size_of(cx, "ruxtui-chip-0"), (120., 24.));
        assert_eq!(size_of(cx, "ruxtui-chip-remove-0"), (24., 24.));
    }

    #[gpui::test]
    fn screen_readers_get_a_list_with_named_buttons(cx: &mut TestAppContext) {
        let (_, cx) = open(cx, false);
        cx.simulate_accessibility_activation();
        cx.simulate_keystrokes("tab");
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        for part in [
            r#""role": "List""#,
            r#""label": "People""#,
            r#""label": "Ana""#,
            r#""label": "Remove Ana""#,
        ] {
            assert!(tree.contains(part), "{part} in {tree}");
        }
    }
}
