use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window,
    div, prelude::*, px,
};

use super::{Align, Button, ButtonVariant, DropdownMenu, IconName, MenuList, button::Joined};

/// Button for the main action, joined to a second one that opens a menu of related actions.
///
/// Give it the main button. The second one takes its variant, its size, and its disabled
/// and loading states. When no action stands out, use [`DropdownMenu`].
///
/// Tab stops at both buttons. On the second one, Enter, Space, Down and Up open the menu,
/// which then works like the one of [`DropdownMenu`].
///
/// ```
/// # use ruxtui::{Button, DropdownButton, MenuEntry, MenuList};
/// DropdownButton::new(
///     "merge",
///     Button::new("merge-now", "Merge").on_click(|_, _window, _cx| println!("merged")),
/// )
/// .menu_label("More ways to merge")
/// .menu(
///     MenuList::new().item(
///         MenuEntry::new("Squash and merge")
///             .on_click(|_, _window, _cx| println!("squashed")),
///     ),
/// );
/// ```
#[derive(IntoElement)]
pub struct DropdownButton {
    id: ElementId,
    button: Button,
    menu_label: SharedString,
    menu: MenuList,
}

impl DropdownButton {
    /// Creates it with an empty menu. `button` is the main action. The `id` must be unique
    /// in the window.
    pub fn new(id: impl Into<ElementId>, button: Button) -> Self {
        Self {
            id: id.into(),
            button,
            menu_label: "More options".into(),
            menu: MenuList::new(),
        }
    }

    /// Sets the related actions.
    pub fn menu(mut self, menu: MenuList) -> Self {
        self.menu = menu;
        self
    }

    /// Name that screen readers give to the second button and to its menu. The default is
    /// "More options".
    pub fn menu_label(mut self, label: impl Into<SharedString>) -> Self {
        self.menu_label = label.into();
        self
    }
}

impl RenderOnce for DropdownButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut button = self.button;
        let label = button.label.clone();
        let has_border = button.variant == ButtonVariant::Outline;

        let mut chevron = Button::icon_only(
            (self.id.clone(), "chevron"),
            self.menu_label,
            IconName::ChevronDown,
        )
        .variant(button.variant)
        .size(button.size)
        .disabled(button.disabled)
        .loading(button.loading)
        // The group has the gap, because the menu lines up with the element around the
        // chevron, which would include a margin.
        .ml(px(0.));
        chevron.hides_spinner = true;

        button.joined = Some(Joined {
            first: true,
            last: false,
        });
        chevron.joined = Some(Joined {
            first: false,
            last: true,
        });

        let menu = DropdownMenu::new((self.id.clone(), "menu"), chevron)
            .align(Align::End)
            .menu(self.menu);
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(label)
            .flex()
            .when(!has_border, |this| this.gap(px(1.)))
            .child(button)
            .child(menu)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{Modifiers, Pixels, Point, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        MenuEntry, Theme,
        components::testing::{draw, measure, press},
        tokens::ControlSize,
    };

    type Log = Rc<RefCell<Vec<&'static str>>>;

    fn show(
        cx: &mut TestAppContext,
        adjust: impl Fn(Button) -> Button + 'static,
    ) -> (Log, &mut VisualTestContext) {
        let log = Log::default();
        let result = log.clone();
        let cx = draw(cx, move || {
            let (main, squash) = (log.clone(), log.clone());
            let button = Button::new("main", "Merge")
                .on_click(move |_, _, _| main.borrow_mut().push("merge"));
            DropdownButton::new("merge", adjust(button)).menu(
                MenuList::new().item(
                    MenuEntry::new("Squash and merge")
                        .on_click(move |_, _, _| squash.borrow_mut().push("squash")),
                ),
            )
        });
        (result, cx)
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.debug_bounds("ruxtui-menu-0").is_some()
    }

    fn click_at(cx: &mut VisualTestContext, position: Point<Pixels>) {
        cx.simulate_click(position, Modifiers::default());
    }

    fn click_main(cx: &mut VisualTestContext) {
        let bounds = cx.debug_bounds("subject").unwrap();
        click_at(cx, bounds.origin + point(px(10.), px(10.)));
    }

    fn click_chevron(cx: &mut VisualTestContext) {
        let bounds = cx.debug_bounds("subject").unwrap();
        click_at(cx, bounds.bottom_right() - point(px(10.), px(10.)));
    }

    #[gpui::test]
    fn each_half_does_its_own_thing(cx: &mut TestAppContext) {
        let (log, cx) = show(cx, |button| button);
        click_main(cx);
        assert_eq!(log.take(), ["merge"]);
        assert!(!is_open(cx));
        click_chevron(cx);
        assert!(is_open(cx));
        assert!(log.take().is_empty());
        click_chevron(cx);
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn the_main_action_closes_the_menu(cx: &mut TestAppContext) {
        let (log, cx) = show(cx, |button| button);
        click_chevron(cx);
        click_main(cx);
        assert!(!is_open(cx));
        assert_eq!(log.take(), ["merge"]);
        press(cx, "enter");
        assert_eq!(log.take(), ["merge"], "focus is on the main button");
    }

    #[gpui::test]
    fn tab_stops_at_both_halves(cx: &mut TestAppContext) {
        let (log, cx) = show(cx, |button| button);
        press(cx, "tab enter");
        assert_eq!(log.take(), ["merge"]);
        press(cx, "down");
        assert!(!is_open(cx), "the arrows belong to the chevron");
        press(cx, "tab enter");
        assert!(is_open(cx));
        press(cx, "enter");
        assert!(!is_open(cx));
        assert_eq!(log.take(), ["squash"]);
        press(cx, "down");
        assert!(is_open(cx), "focus went back to the chevron");
        press(cx, "escape shift-tab space");
        assert_eq!(log.take(), ["merge"]);
    }

    #[gpui::test]
    fn the_menu_ends_where_the_button_ends(cx: &mut TestAppContext) {
        for variant in [ButtonVariant::Primary, ButtonVariant::Outline] {
            let cx = draw(cx, move || {
                let main = Button::new("main", "Merge the pull request into the main branch");
                DropdownButton::new("merge", main.variant(variant))
                    .menu(MenuList::new().item(MenuEntry::new("Squash")))
            });
            click_chevron(cx);
            let button = cx.debug_bounds("subject").unwrap();
            let menu = cx.debug_bounds("ruxtui-menu-0").unwrap();
            assert_eq!(
                menu.top_right(),
                button.bottom_right() + point(px(0.), px(4.)),
                "{variant:?}"
            );
        }
    }

    #[gpui::test]
    fn disabled_and_loading_reach_both_halves(cx: &mut TestAppContext) {
        let states: [fn(Button) -> Button; 2] = [
            |button| button.disabled(true),
            |button| button.loading(true),
        ];
        for adjust in states {
            let (log, cx) = show(cx, adjust);
            click_main(cx);
            click_chevron(cx);
            press(cx, "tab enter down tab enter down");
            assert!(!is_open(cx));
            assert!(log.take().is_empty());
        }
    }

    #[gpui::test]
    fn the_chevron_follows_the_size_and_the_variant(cx: &mut TestAppContext) {
        let mut size_with = |variant, size| {
            // An icon gives the main half a known width.
            measure(draw(cx, move || {
                let main = Button::icon_only("main", "Merge", IconName::GitMerge);
                DropdownButton::new("merge", main.variant(variant).size(size))
            }))
        };
        for (size, height) in [
            (ControlSize::Sm, 28.),
            (ControlSize::Md, 32.),
            (ControlSize::Lg, 36.),
        ] {
            assert_eq!(
                size_with(ButtonVariant::Outline, size),
                (height * 2., height)
            );
            assert_eq!(
                size_with(ButtonVariant::Secondary, size),
                (height * 2. + 1., height)
            );
        }
    }

    #[gpui::test]
    fn names_both_halves_in_both_themes(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            DropdownButton::new("merge", Button::new("main", "Merge"))
                .menu_label("More ways to merge")
                .menu(MenuList::new().item(MenuEntry::new("Squash")))
        });
        cx.simulate_accessibility_activation();
        for theme in [Theme::light(), Theme::dark()] {
            cx.update(|_, cx| theme.apply(cx));
            cx.run_until_parked();
            let tree = cx
                .update(|window, _| window.debug_a11y_tree_json())
                .unwrap();
            for expected in [
                r#""role": "Group""#,
                r#""label": "Merge""#,
                r#""label": "More ways to merge""#,
                r#""expanded": false"#,
            ] {
                assert!(tree.contains(expected), "{expected} in {tree}");
            }
        }
    }
}
