use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    ActiveTheme, Button, ButtonVariant, Field, GroupBox, Select, Slider, Switch, Theme, ThemeMode,
    Toast, ToastVariant,
};

const MODES: [(&str, ThemeMode); 2] = [("Light", ThemeMode::Light), ("Dark", ThemeMode::Dark)];
const START: [&str; 3] = ["Last session", "Empty window", "Welcome page"];

/// Settings that change the application at once.
pub struct Preferences {
    font_size: f32,
    start: usize,
    autosave: bool,
    updates: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            font_size: 14.,
            start: 0,
            autosave: true,
            updates: true,
        }
    }
}

impl Preferences {
    fn appearance(&self, cx: &mut Context<Self>) -> GroupBox {
        let mode = MODES.iter().position(|(_, mode)| *mode == cx.theme().mode);
        GroupBox::new("appearance", "Appearance")
            .child(
                Field::new("mode", "Theme").child(
                    Select::new("mode", "Theme")
                        .options(MODES.map(|(name, _)| name))
                        .selected(mode)
                        .on_change(|index, _, cx| Theme::for_mode(MODES[*index].1).apply(cx)),
                ),
            )
            .child(
                Field::new("font-size", format!("Font size: {}", self.font_size)).child(
                    Slider::new("font-size", "Font size")
                        .range(10., 24.)
                        .value(self.font_size)
                        .on_change(cx.listener(|this, size: &f32, _, cx| {
                            this.font_size = *size;
                            cx.notify();
                        })),
                ),
            )
    }

    fn general(&self, cx: &mut Context<Self>) -> GroupBox {
        GroupBox::new("general", "General")
            .child(
                Field::new("start", "Open on start").child(
                    Select::new("start", "Open on start")
                        .options(START)
                        .selected(Some(self.start))
                        .on_change(cx.listener(|this, index: &usize, _, cx| {
                            this.start = *index;
                            cx.notify();
                        })),
                ),
            )
            .child(
                Switch::new("autosave", "Save files automatically")
                    .checked(self.autosave)
                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                        this.autosave = *on;
                        cx.notify();
                    })),
            )
            .child(
                Switch::new("updates", "Check for updates")
                    .checked(self.updates)
                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                        this.updates = *on;
                        cx.notify();
                    })),
            )
    }
}

impl Render for Preferences {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .max_w(px(480.))
            .child(self.appearance(cx))
            .child(self.general(cx))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("reset", "Reset")
                            .variant(ButtonVariant::Outline)
                            .on_click(cx.listener(|this, _, _, cx| {
                                *this = Self::default();
                                cx.notify();
                            })),
                    )
                    .child(Button::new("save", "Save").on_click(|_, window, cx| {
                        Toast::new("Preferences saved")
                            .variant(ToastVariant::Success)
                            .show(window, cx);
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn the_theme_changes_at_once_and_reset_restores_the_rest(cx: &mut TestAppContext) {
        let (preferences, cx) = open(cx, |_| Preferences::default());
        cx.update(|_, cx| Theme::light().apply(cx));
        cx.simulate_keystrokes("tab down down enter");
        assert_eq!(cx.update(|_, cx| cx.theme().mode), ThemeMode::Dark);

        cx.simulate_keystrokes("tab right");
        preferences.read_with(cx, |preferences, _| assert_eq!(preferences.font_size, 15.));
        activate(cx, 4);
        preferences.read_with(cx, |preferences, _| assert_eq!(preferences.font_size, 14.));
    }
}
