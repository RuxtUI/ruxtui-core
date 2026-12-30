use gpui::{
    Context, Div, Entity, FontFeatures, Hsla, IntoElement, ParentElement, Render, Role,
    SharedString, Styled, Subscription, Toggled, Window, div, prelude::*, px, rgb,
};
use ruxtui::{
    ActiveTheme, Button, ButtonVariant, Combobox, CopyButton, Dialog, IconName, Input, InputChange,
    Slider, ThemeMode, Toggle, ToggleVariant,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

use crate::theme_options::{
    BASES, COLORS, Choices, MAX_RADIUS, Primary, STYLES, SYSTEM_FONT, contrast, parse_hex,
};

/// Changes the theme of the whole application while it runs, and writes the code for it.
pub struct ThemePanel {
    choices: Choices,
    /// Families that this computer has, after the ones that need no files.
    fonts: Vec<SharedString>,
    hex: Entity<Input>,
    code_open: bool,
    _hex_changes: Subscription,
}

impl ThemePanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let installed = cx.text_system().all_font_names();
        let fonts = ["Geist", SYSTEM_FONT]
            .into_iter()
            .map(SharedString::from)
            .chain(
                installed
                    .into_iter()
                    // Names with a sign are internal ones of the system.
                    .filter(|name| name != "Geist" && !name.starts_with(['.', '@']))
                    .map(SharedString::from),
            )
            .collect();
        let hex = cx.new(|cx| Input::new("Any other color", cx).placeholder("#F15322"));
        let hex_changes = cx.subscribe(&hex, |this, _, event, cx| {
            if let InputChange::Change(value) = event
                && let Some(color) = parse_hex(value)
            {
                this.change(|choices| choices.primary = Primary::Custom(color), cx);
            }
        });
        Self {
            choices: Choices::default(),
            fonts,
            hex,
            code_open: false,
            _hex_changes: hex_changes,
        }
    }

    pub fn set_mode(&self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.choices.theme(mode).apply(cx);
    }

    fn change(&mut self, change: impl FnOnce(&mut Choices), cx: &mut Context<Self>) {
        change(&mut self.choices);
        self.set_mode(cx.theme().mode, cx);
        cx.notify();
    }

    /// A choice other than typing a color, which leaves the field without one.
    fn pick(&mut self, change: impl FnOnce(&mut Choices), cx: &mut Context<Self>) {
        self.change(change, cx);
        if !matches!(self.choices.primary, Primary::Custom(_)) {
            self.hex.update(cx, |hex, cx| hex.set_value("", cx));
        }
    }

    fn styles(&self, cx: &mut Context<Self>) -> Div {
        let options = STYLES.iter().enumerate().map(|(index, style)| {
            option(style.name, index == self.choices.style).on_change(cx.listener(
                move |this, _: &bool, _, cx| {
                    this.pick(
                        |choices| {
                            choices.style = index;
                            choices.radius = STYLES[index].radius;
                        },
                        cx,
                    );
                },
            ))
        });
        part("Style", None, cx)
            .child(wrap().children(options))
            .child(hint(STYLES[self.choices.style].about, cx))
    }

    fn bases(&self, cx: &mut Context<Self>) -> Div {
        let options = BASES.iter().enumerate().map(|(index, base)| {
            option(base.name, index == self.choices.base).on_change(cx.listener(
                move |this, _: &bool, _, cx| this.pick(|choices| choices.base = index, cx),
            ))
        });
        part("Base color", None, cx).child(wrap().children(options))
    }

    fn colors(&self, cx: &mut Context<Self>) -> Div {
        let mode = cx.theme().mode;
        let name = match self.choices.primary {
            Primary::Base => "Same as base".into(),
            Primary::Listed(index) => COLORS[index].0.into(),
            Primary::Custom(color) => format!("#{color:06X}"),
        };
        let of_base = Choices {
            primary: Primary::Base,
            ..self.choices.clone()
        }
        .palette(mode)
        .primary;
        let swatches = std::iter::once(("Same as base", of_base, Primary::Base)).chain(
            COLORS
                .iter()
                .enumerate()
                .map(|(index, (name, light, dark))| {
                    let color = if mode == ThemeMode::Dark {
                        *dark
                    } else {
                        *light
                    };
                    (*name, color, Primary::Listed(index))
                }),
        );
        let swatches: Vec<_> = swatches
            .map(|(name, color, primary)| self.swatch(name, rgb(color).into(), primary, cx))
            .collect();
        part("Primary color", Some(name.into()), cx)
            .child(wrap().children(swatches))
            .child(self.hex.clone())
    }

    fn swatch(
        &self,
        name: &'static str,
        color: Hsla,
        primary: Primary,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = &cx.theme().colors;
        let (ring, muted) = (colors.ring, colors.muted);
        let pressed = self.choices.primary == primary;
        div()
            .id(name)
            .debug_selector(|| name.into())
            .role(Role::Button)
            .aria_label(name)
            .aria_toggled(if pressed {
                Toggled::True
            } else {
                Toggled::False
            })
            .tab_index(0)
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.))
            .rounded(px(8.))
            .border_2()
            .border_color(if pressed {
                colors.foreground
            } else {
                gpui::transparent_black()
            })
            .cursor_pointer()
            .hover(|style| style.bg(muted))
            .focus_visible(|style| style.border_color(ring))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.pick(|choices| choices.primary = primary, cx);
            }))
            .child(div().size(px(18.)).rounded_full().bg(color))
    }

    fn radius(&self, cx: &mut Context<Self>) -> Div {
        let radius = self.choices.radius;
        part("Radius", Some(format!("{radius} px").into()), cx).child(
            Slider::new("theme-radius", "Radius")
                .range(0., MAX_RADIUS)
                .value(radius)
                .on_change(cx.listener(|this, radius: &f32, _, cx| {
                    this.pick(|choices| choices.radius = *radius, cx);
                })),
        )
    }

    fn font(&self, cx: &mut Context<Self>) -> Div {
        let selected = self
            .fonts
            .iter()
            .position(|font| *font == self.choices.font);
        let names = self.fonts.iter().map(|font| match font.as_str() {
            SYSTEM_FONT => "System".into(),
            _ => font.clone(),
        });
        part("Font", None, cx)
            .child(
                Combobox::new("theme-font", "Font")
                    .search_placeholder("Search the fonts of this computer")
                    .options(names)
                    .selected(selected)
                    .on_change(cx.listener(|this, index: &Option<usize>, _, cx| {
                        if let Some(index) = *index {
                            let font = this.fonts[index].to_string();
                            this.pick(|choices| choices.font = font, cx);
                        }
                    })),
            )
            .child(hint(self.font_hint(), cx))
    }

    fn font_hint(&self) -> &'static str {
        match self.choices.font.as_str() {
            "Geist" => "Comes with RuxtUI.",
            SYSTEM_FONT => "The interface font of each system.",
            _ => "Other computers may not have it. Add its files to your program.",
        }
    }

    fn contrast(&self, cx: &Context<Self>) -> Div {
        let palette = self.choices.palette(cx.theme().mode);
        let row = |name: &'static str, ratio: f32, minimum: f32| {
            let enough = ratio >= minimum;
            // Rounded down, so that a ratio below the minimum never looks like it.
            let ratio = (ratio * 10.).floor() / 10.;
            let verdict = if enough { "good" } else { "too low" };
            div().flex().justify_between().child(name).child(
                div()
                    .font_weight(weight::MEDIUM)
                    .when(!enough, |this| {
                        this.text_color(cx.theme().colors.destructive)
                    })
                    .child(format!("{ratio:.1}:1, {verdict}")),
            )
        };
        part("Contrast", None, cx).child(
            div()
                .text_token(text::SM)
                .child(row(
                    "Text on primary",
                    contrast(palette.primary, palette.on_primary),
                    4.5,
                ))
                .child(row(
                    "Primary on window",
                    contrast(palette.primary, palette.window),
                    3.,
                )),
        )
    }

    fn actions(&self, cx: &mut Context<Self>) -> Div {
        let button = |id, label| {
            Button::new(id, label)
                .variant(ButtonVariant::Outline)
                .flex_1()
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(space::SM)
            .p(space::LG)
            .border_t_1()
            .border_color(cx.theme().colors.border)
            .child(
                div()
                    .flex()
                    .gap(space::SM)
                    .child(
                        button("theme-shuffle", "Shuffle")
                            .icon(IconName::Shuffle)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pick(|choices| *choices = choices.shuffled(), cx);
                            })),
                    )
                    .child(button("theme-reset", "Reset").on_click(cx.listener(
                        |this, _, _, cx| this.pick(|choices| *choices = Choices::default(), cx),
                    ))),
            )
            .child(
                div().debug_selector(|| "theme-code".into()).child(
                    Button::new("theme-code", "Get code")
                        .w_full()
                        .on_click(cx.listener(|this, _, _, cx| this.show_code(true, cx))),
                ),
            )
    }

    fn show_code(&mut self, open: bool, cx: &mut Context<Self>) {
        self.code_open = open;
        cx.notify();
    }

    fn code(&self, cx: &mut Context<Self>) -> Dialog {
        let theme = cx.theme();
        let code = self.choices.code(theme.mode);
        let close = cx.weak_entity();
        Dialog::new("theme-code-dialog", "Your theme in Rust")
            .description("Run it once, right after ruxtui::init.")
            .max_w(px(620.))
            .open(self.code_open)
            .on_close(move |_, cx| {
                close.update(cx, |this, cx| this.show_code(false, cx)).ok();
            })
            .child(
                div()
                    .id("theme-code-text")
                    .overflow_x_scroll()
                    .p(space::LG)
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(theme.colors.border)
                    .bg(theme.colors.muted.opacity(0.5))
                    .font_family(theme.mono_font_family.clone())
                    .font_features(FontFeatures::disable_ligatures())
                    .text_token(text::SM)
                    .whitespace_nowrap()
                    .child(code.clone()),
            )
            .action(CopyButton::new("theme-copy", code))
    }
}

fn wrap() -> Div {
    div().flex().flex_wrap().gap(space::XS)
}

fn option(name: &'static str, pressed: bool) -> Toggle {
    Toggle::new(name, name)
        .variant(ToggleVariant::Outline)
        .size(ControlSize::Sm)
        .pressed(pressed)
}

fn hint(text: &'static str, cx: &Context<ThemePanel>) -> Div {
    div()
        .text_token(text::XS)
        .text_color(cx.theme().colors.muted_foreground)
        .child(text)
}

fn part(title: &'static str, value: Option<SharedString>, cx: &Context<ThemePanel>) -> Div {
    div().flex().flex_col().flex_none().gap(space::SM).child(
        div()
            .flex()
            .justify_between()
            .text_token(text::SM)
            .child(div().font_weight(weight::MEDIUM).child(title))
            .children(value.map(|value| {
                div()
                    .text_color(cx.theme().colors.muted_foreground)
                    .child(value)
            })),
    )
}

impl Render for ThemePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(272.))
            .h_full()
            .border_l_1()
            .border_color(cx.theme().colors.border)
            .child(
                div()
                    .id("theme-panel")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap(space::XL)
                    .p(space::LG)
                    .child(self.styles(cx))
                    .child(self.bases(cx))
                    .child(self.colors(cx))
                    .child(self.radius(cx))
                    .child(self.font(cx))
                    .child(self.contrast(cx)),
            )
            .child(self.actions(cx))
            .child(self.code(cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext};
    use ruxtui::Theme;

    use super::*;
    use crate::testing::{activate, open};

    fn theme(cx: &mut VisualTestContext) -> Theme {
        cx.update(|_, cx| cx.theme().clone())
    }

    #[gpui::test]
    fn changes_the_application_at_once(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx, ThemePanel::new);
        cx.update(|_, cx| Theme::dark().apply(cx));
        let anvil = STYLES
            .iter()
            .position(|style| style.name == "Anvil")
            .unwrap();
        activate(cx, anvil + 1);
        assert_eq!(theme(cx).radius, px(0.));
        assert_eq!(theme(cx).mode, ThemeMode::Dark);

        let teal = cx.debug_bounds("Teal").expect("the swatch was painted");
        cx.simulate_click(teal.center(), Modifiers::default());
        let expected = panel.read_with(cx, |panel, _| panel.choices.theme(ThemeMode::Dark));
        assert_eq!(theme(cx), expected);
        assert_ne!(expected.colors.primary, Theme::dark().colors.primary);

        cx.update(|_, cx| panel.update(cx, |panel, cx| panel.set_mode(ThemeMode::Light, cx)));
        assert_eq!(theme(cx).mode, ThemeMode::Light);
        assert_eq!(theme(cx).radius, px(0.));
    }

    #[gpui::test]
    fn takes_a_typed_color_and_forgets_it_with_another_pick(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx, ThemePanel::new);
        let hex = panel.read_with(cx, |panel, _| panel.hex.clone());
        cx.update(|window, cx| {
            let focus = gpui::Focusable::focus_handle(&hex, cx);
            window.focus(&focus, cx);
        });
        cx.simulate_input("#ffee00");
        assert_eq!(theme(cx).colors.primary, rgb(0xFFEE00).into());

        let red = cx.debug_bounds("Red").expect("the swatch was painted");
        cx.simulate_click(red.center(), Modifiers::default());
        assert_eq!(hex.read_with(cx, |hex, _| hex.value().to_string()), "");
        assert_eq!(
            panel.read_with(cx, |panel, _| panel.choices.primary),
            Primary::Listed(1)
        );
    }

    #[gpui::test]
    fn shows_the_code_and_starts_again(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx, ThemePanel::new);
        let button = cx
            .debug_bounds("theme-code")
            .expect("the button was painted");
        cx.simulate_click(button.center(), Modifiers::default());
        assert!(panel.read_with(cx, |panel, _| panel.code_open));
        cx.simulate_keystrokes("escape");
        assert!(!panel.read_with(cx, |panel, _| panel.code_open));

        cx.update(|_, cx| {
            panel.update(cx, |panel, cx| {
                panel.pick(|choices| choices.font = SYSTEM_FONT.into(), cx);
                assert_eq!(panel.font_hint(), "The interface font of each system.");
                panel.pick(|choices| choices.font = "Arial".into(), cx);
                assert!(panel.font_hint().contains("Add its files"));
                panel.pick(|choices| *choices = Choices::default(), cx);
                assert_eq!(panel.font_hint(), "Comes with RuxtUI.");
            });
        });
        let mode = theme(cx).mode;
        assert_eq!(theme(cx), Theme::for_mode(mode));
    }
}
