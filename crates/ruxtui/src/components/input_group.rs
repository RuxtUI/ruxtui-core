use gpui::{
    AnyElement, App, CursorStyle, Entity, Focusable, IntoElement, MouseButton, ParentElement, Rems,
    RenderOnce, Role, SharedString, Styled, Window, div, prelude::*, px, rems,
};

use super::{Button, Icon, IconName, Input, Kbd, focus};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, weight},
};

const BUTTON_HEIGHT: Rems = rems(1.5);
const BUTTON_PADDING: Rems = rems(0.375);
/// Padding of the text on a side that has an addon.
const PADDING_NEXT_TO_ADDON: Rems = rems(0.375);

/// Text field with icons, text, keys or buttons inside its outline.
///
/// The group shows the size, focus, invalid and disabled states of the [`Input`], so
/// set them on the input. A click anywhere but on a control focuses the field.
///
/// Addons are icons, text, a [`Kbd`] or a [`Button`]. See [`InputGroupAddon`].
///
/// ```
/// # use gpui::Entity;
/// # use ruxtui::{Button, ButtonVariant, IconName, Input, InputGroup, Kbd};
/// # fn example(search: Entity<Input>, address: Entity<Input>) {
/// InputGroup::new(search)
///     .leading(IconName::Search)
///     .trailing(Kbd::shortcut("secondary-k"));
///
/// InputGroup::new(address).leading("https://").trailing(
///     Button::icon_only("copy", "Copy", IconName::Copy)
///         .variant(ButtonVariant::Ghost)
///         .on_click(|_, _window, _cx| { /* ... */ }),
/// );
/// # }
/// ```
#[derive(IntoElement)]
pub struct InputGroup {
    input: Entity<Input>,
    leading: Vec<InputGroupAddon>,
    trailing: Vec<InputGroupAddon>,
}

impl InputGroup {
    /// Puts a field in a group. Create the input once and keep its [`Entity`].
    pub fn new(input: Entity<Input>) -> Self {
        Self {
            input,
            leading: Vec::new(),
            trailing: Vec::new(),
        }
    }

    /// Adds something before the text. Several addons appear in the order they are
    /// added.
    pub fn leading(mut self, addon: impl Into<InputGroupAddon>) -> Self {
        self.leading.push(addon.into());
        self
    }

    /// Adds something after the text. Several addons appear in the order they are
    /// added.
    pub fn trailing(mut self, addon: impl Into<InputGroupAddon>) -> Self {
        self.trailing.push(addon.into());
        self
    }
}

/// What an [`InputGroup`] shows next to the text.
///
/// It is made from an [`IconName`], text, a [`Kbd`], a [`Button`] or, for anything
/// else, an [`AnyElement`]. A button is resized to fit inside the field and keeps its
/// variant.
pub struct InputGroupAddon(Kind);

enum Kind {
    Icon(IconName),
    Text(SharedString),
    Kbd(Kbd),
    Button(Box<Button>),
    Element(AnyElement),
}

impl From<IconName> for InputGroupAddon {
    fn from(icon: IconName) -> Self {
        Self(Kind::Icon(icon))
    }
}

impl From<SharedString> for InputGroupAddon {
    fn from(text: SharedString) -> Self {
        Self(Kind::Text(text))
    }
}

impl From<&'static str> for InputGroupAddon {
    fn from(text: &'static str) -> Self {
        Self(Kind::Text(text.into()))
    }
}

impl From<String> for InputGroupAddon {
    fn from(text: String) -> Self {
        Self(Kind::Text(text.into()))
    }
}

impl From<Kbd> for InputGroupAddon {
    fn from(kbd: Kbd) -> Self {
        Self(Kind::Kbd(kbd))
    }
}

impl From<Button> for InputGroupAddon {
    fn from(button: Button) -> Self {
        Self(Kind::Button(Box::new(button)))
    }
}

impl From<AnyElement> for InputGroupAddon {
    fn from(element: AnyElement) -> Self {
        Self(Kind::Element(element))
    }
}

impl InputGroupAddon {
    /// Space to the outline. Shapes with their own fill sit closer to it.
    fn edge_padding(&self) -> Rems {
        match self.0 {
            Kind::Button(_) => rems(0.2),
            Kind::Kbd(_) => rems(0.35),
            Kind::Icon(_) | Kind::Text(_) | Kind::Element(_) => space::SM,
        }
    }

    pub(super) fn render(self, index: usize, size: ControlSize, cx: &App) -> AnyElement {
        match self.0 {
            Kind::Icon(icon) => Icon::new(icon).into_any_element(),
            Kind::Text(text) => div()
                .id(index)
                .role(Role::Label)
                .aria_label(text.clone())
                .whitespace_nowrap()
                .child(text)
                .into_any_element(),
            Kind::Kbd(kbd) => kbd.into_any_element(),
            Kind::Button(button) => {
                let is_square = button.icon_only;
                let button = button
                    .size(ControlSize::Sm)
                    .h(BUTTON_HEIGHT)
                    .gap(space::XS)
                    .rounded((cx.theme().radius - px(3.)).max(px(0.)))
                    .text_token(size.text());
                div()
                    // A click on a disabled button must not focus the field.
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .child(if is_square {
                        button.w(BUTTON_HEIGHT)
                    } else {
                        button.px(BUTTON_PADDING)
                    })
                    .into_any_element()
            }
            Kind::Element(element) => element,
        }
    }
}

impl RenderOnce for InputGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text_padding = |addons: &[InputGroupAddon]| {
            if addons.is_empty() {
                ControlSize::PADDING
            } else {
                PADDING_NEXT_TO_ADDON
            }
        };
        let padding = (text_padding(&self.leading), text_padding(&self.trailing));
        self.input
            .update(cx, |input, _| input.grouped = Some(padding));

        let input = self.input.read(cx);
        let (label, size) = (input.label.clone(), input.size);
        let (disabled, invalid) = (input.disabled, input.invalid);
        let focus = input.focus_handle(cx);
        let theme = cx.theme();
        let colors = &theme.colors;
        let (border, ring) = if invalid {
            let alpha = if theme.is_dark() { 0.4 } else { 0.2 };
            (colors.destructive, Some(colors.destructive.opacity(alpha)))
        } else if !disabled && focus.is_focused(window) {
            (colors.ring, Some(colors.ring.opacity(0.5)))
        } else {
            (colors.input, None)
        };
        let fill = if disabled {
            colors.input.opacity(0.5)
        } else {
            theme.control_fill()
        };

        let leading_edge = self.leading.first().map(InputGroupAddon::edge_padding);
        let trailing_edge = self.trailing.last().map(InputGroupAddon::edge_padding);
        let side = |id: &'static str, addons: Vec<InputGroupAddon>| {
            div()
                .id(id)
                .debug_selector(|| format!("ruxtui-input-group-{id}"))
                .flex()
                .flex_none()
                .items_center()
                .gap(space::SM)
                .text_color(colors.muted_foreground)
                .font_weight(weight::MEDIUM)
                .children(
                    addons
                        .into_iter()
                        .enumerate()
                        .map(|(index, addon)| addon.render(index, size, cx)),
                )
        };

        div()
            .id(("ruxtui-input-group", self.input.entity_id()))
            .role(Role::Group)
            .aria_label(label)
            .flex()
            .items_center()
            .w_full()
            .h(size.height())
            .rounded(theme.radius)
            .border_1()
            .border_color(border)
            .bg(fill)
            .text_token(size.text())
            .when_some(ring, |this, color| {
                this.child(focus::ring(color, theme.radius))
            })
            .map(|this| {
                if disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                this.cursor(CursorStyle::IBeam).on_mouse_down(
                    MouseButton::Left,
                    move |_, window, cx| {
                        // The input or another control has already taken the click.
                        if !window.default_prevented() {
                            window.focus(&focus, cx);
                            window.prevent_default();
                            window.request_virtual_keyboard();
                        }
                    },
                )
            })
            .when_some(leading_edge, |this, edge| {
                this.child(side("leading", self.leading).pl(edge))
            })
            .child(div().flex_1().min_w_0().h_full().child(self.input))
            .when_some(trailing_edge, |this, edge| {
                this.child(side("trailing", self.trailing).pr(edge))
            })
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::{
        Theme,
        components::testing::{click, draw, measure, press, size_of},
    };

    const LEADING: &str = "ruxtui-input-group-leading";
    const TRAILING: &str = "ruxtui-input-group-trailing";

    fn open(
        cx: &mut TestAppContext,
        configure: impl FnOnce(Input) -> Input,
        build: impl Fn(InputGroup) -> InputGroup + 'static,
    ) -> (Entity<Input>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx).unwrap());
        let input = cx.new(|cx| configure(Input::new("Address", cx)));
        let field = input.clone();
        let cx = draw(cx, move || {
            div()
                .w(px(300.))
                .child(build(InputGroup::new(field.clone())))
        });
        (input, cx)
    }

    fn is_focused(input: &Entity<Input>, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| input.focus_handle(cx).is_focused(window))
    }

    fn value(input: &Entity<Input>, cx: &mut VisualTestContext) -> String {
        input.read_with(cx, |input, _| input.value().to_string())
    }

    fn copy_button(clicks: &Rc<Cell<u32>>) -> Button {
        let clicks = clicks.clone();
        Button::icon_only("copy", "Copy", IconName::Copy)
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
    }

    #[gpui::test]
    fn is_as_tall_as_a_field_of_the_same_size(cx: &mut TestAppContext) {
        for (size, height) in [
            (ControlSize::Sm, 28.),
            (ControlSize::Md, 32.),
            (ControlSize::Lg, 36.),
        ] {
            let (_, cx) = open(
                cx,
                |input| input.size(size),
                |group| {
                    group
                        .leading("https://")
                        .trailing(Button::new("go", "Go"))
                        .trailing(Kbd::new("K"))
                },
            );
            assert_eq!(measure(cx), (300., height));
        }
    }

    #[gpui::test]
    fn addons_have_the_measurements_of_shadcn(cx: &mut TestAppContext) {
        let edge_and_width = |cx: &mut TestAppContext, addon: fn() -> InputGroupAddon| {
            let (_, cx) = open(cx, |input| input, move |group| group.trailing(addon()));
            size_of(cx, TRAILING)
        };
        assert_eq!(edge_and_width(cx, || IconName::Search.into()), (24., 16.));
        let (width, height) = edge_and_width(cx, || {
            Button::icon_only("copy", "Copy", IconName::Copy).into()
        });
        assert!((width - 27.2).abs() < 0.6, "{width}");
        assert_eq!(height, 24.);
        let (width, _) = edge_and_width(cx, || Kbd::new("I").into());
        assert!((width - 25.6).abs() < 0.6, "{width}");
    }

    #[gpui::test]
    fn takes_text_and_elements(cx: &mut TestAppContext) {
        let (_, cx) = open(
            cx,
            |input| input,
            |group| {
                group
                    .leading(SharedString::from("a"))
                    .leading(String::from("b"))
                    .trailing(div().size(px(10.)).into_any_element())
            },
        );
        assert!(size_of(cx, LEADING).0 > 16.);
        assert_eq!(size_of(cx, TRAILING), (18., 10.));
    }

    #[gpui::test]
    fn a_click_on_an_addon_focuses_the_field(cx: &mut TestAppContext) {
        for selector in [LEADING, TRAILING] {
            let (input, cx) = open(
                cx,
                |input| input,
                |group| group.leading("https://").trailing(IconName::Search),
            );
            assert!(!is_focused(&input, cx));
            click(cx, selector);
            assert!(is_focused(&input, cx));
            cx.simulate_input("ruxtui");
            assert_eq!(value(&input, cx), "ruxtui");
        }
    }

    #[gpui::test]
    fn a_click_on_the_text_moves_the_caret(cx: &mut TestAppContext) {
        let (input, cx) = open(
            cx,
            |input| input.default_value("ruxtui"),
            |group| group.leading("https://"),
        );
        let leading = cx.debug_bounds(LEADING).unwrap();
        let text_padding = point(leading.right() + px(2.), leading.center().y);
        cx.simulate_click(text_padding, Modifiers::default());
        cx.simulate_input("my-");
        assert_eq!(value(&input, cx), "my-ruxtui");
    }

    #[gpui::test]
    fn a_click_on_a_button_only_activates_it(cx: &mut TestAppContext) {
        for disabled in [false, true] {
            let clicks = Rc::new(Cell::new(0));
            let log = clicks.clone();
            let (input, cx) = open(
                cx,
                |input| input,
                move |group| group.trailing(copy_button(&log).disabled(disabled)),
            );
            click(cx, TRAILING);
            assert_eq!(clicks.get(), u32::from(!disabled));
            assert!(!is_focused(&input, cx));
        }
    }

    #[gpui::test]
    fn tab_goes_from_the_field_to_the_button(cx: &mut TestAppContext) {
        let clicks = Rc::new(Cell::new(0));
        let log = clicks.clone();
        let (input, cx) = open(
            cx,
            |input| input,
            move |group| group.leading(IconName::Search).trailing(copy_button(&log)),
        );
        press(cx, "tab");
        assert!(is_focused(&input, cx));
        press(cx, "tab enter");
        assert!(!is_focused(&input, cx));
        assert_eq!(clicks.get(), 1);
    }

    #[gpui::test]
    fn a_disabled_field_ignores_clicks_on_addons(cx: &mut TestAppContext) {
        let (input, cx) = open(
            cx,
            |input| input.disabled(true),
            |group| group.leading("https://"),
        );
        click(cx, LEADING);
        assert!(!is_focused(&input, cx));
    }

    #[gpui::test]
    fn paints_every_state_in_both_themes(cx: &mut TestAppContext) {
        for theme in [Theme::light, Theme::dark] {
            for (disabled, invalid) in [(false, false), (true, false), (false, true)] {
                let (input, cx) = open(
                    cx,
                    |input| input.disabled(disabled).invalid(invalid),
                    |group| group.leading(IconName::Search),
                );
                cx.update(|_, cx| theme().apply(cx));
                press(cx, "tab");
                assert_eq!(is_focused(&input, cx), !disabled);
                assert_eq!(measure(cx), (300., 32.));
            }
        }
    }

    #[gpui::test]
    fn the_input_gets_its_outline_back_outside_the_group(cx: &mut TestAppContext) {
        let (input, cx) = open(cx, |input| input, |group| group.leading("https://"));
        assert!(input.read_with(cx, |input, _| input.grouped.is_none()));
    }
}
