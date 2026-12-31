//! Light and dark themes, and access to the active theme.

use gpui::{App, Global, Hsla, Pixels, SharedString, WindowAppearance, px, rgb, white};

/// Light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    /// Light background.
    #[default]
    Light,
    /// Dark background.
    Dark,
}

impl From<WindowAppearance> for ThemeMode {
    fn from(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::Light,
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::Dark,
        }
    }
}

/// Semantic palette, named after the shadcn/ui theme variables.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeColors {
    /// Window background.
    pub background: Hsla,
    /// Main text.
    pub foreground: Hsla,
    /// Card background.
    pub card: Hsla,
    /// Text on cards.
    pub card_foreground: Hsla,
    /// Background of floating surfaces: dialogs and select lists.
    pub popover: Hsla,
    /// Text on floating surfaces.
    pub popover_foreground: Hsla,
    /// Main action and selection.
    pub primary: Hsla,
    /// Content on `primary`.
    pub primary_foreground: Hsla,
    /// Supporting action.
    pub secondary: Hsla,
    /// Content on `secondary`.
    pub secondary_foreground: Hsla,
    /// Subtle fill: hover, footers, code.
    pub muted: Hsla,
    /// Supporting text.
    pub muted_foreground: Hsla,
    /// Destructive action and error.
    pub destructive: Hsla,
    /// Something worth knowing.
    pub info: Hsla,
    /// Something that worked or is available.
    pub success: Hsla,
    /// Something that may need care.
    pub warning: Hsla,
    /// Dividers and surface outlines.
    pub border: Hsla,
    /// Control outlines.
    pub input: Hsla,
    /// Focus ring.
    pub ring: Hsla,
    /// Series of a chart, in order. Neighbors stay apart for people who see fewer colors,
    /// so keep that in mind when you change them.
    pub charts: [Hsla; 5],
}

/// Application theme. The fields are public: start from [`Theme::light`] or
/// [`Theme::dark`], change what you need and call [`Theme::apply`].
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Light or dark.
    pub mode: ThemeMode,
    /// Interface font family.
    pub font_family: SharedString,
    /// Font family of code, with characters of the same width.
    pub mono_font_family: SharedString,
    /// Corner radius of controls. Every other radius derives from it.
    pub radius: Pixels,
    /// Palette.
    pub colors: ThemeColors,
}

impl Global for Theme {}

impl Theme {
    /// Light theme.
    pub fn light() -> Self {
        Self::new(
            ThemeMode::Light,
            ThemeColors {
                background: hex(0xFFFFFF),
                foreground: hex(0x0A0A0A),
                card: hex(0xFFFFFF),
                card_foreground: hex(0x0A0A0A),
                popover: hex(0xFFFFFF),
                popover_foreground: hex(0x0A0A0A),
                primary: hex(0x171717),
                primary_foreground: hex(0xFAFAFA),
                secondary: hex(0xF5F5F5),
                secondary_foreground: hex(0x171717),
                muted: hex(0xF5F5F5),
                muted_foreground: hex(0x737373),
                // Darker than shadcn's #E7000B, which misses AA on its own tint.
                destructive: hex(0xD4000A),
                info: hex(0x1447E6),
                success: hex(0x007A33),
                warning: hex(0x9A5800),
                border: hex(0xE5E5E5),
                input: hex(0xE5E5E5),
                ring: hex(0xA1A1A1),
                charts: [0x257DE0, 0xF47230, 0x00B894, 0xF2A600, 0xEE7FAC].map(hex),
            },
        )
    }

    /// Dark theme.
    pub fn dark() -> Self {
        Self::new(
            ThemeMode::Dark,
            ThemeColors {
                background: hex(0x0A0A0A),
                foreground: hex(0xFAFAFA),
                card: hex(0x171717),
                card_foreground: hex(0xFAFAFA),
                popover: hex(0x171717),
                popover_foreground: hex(0xFAFAFA),
                primary: hex(0xE5E5E5),
                primary_foreground: hex(0x171717),
                secondary: hex(0x262626),
                secondary_foreground: hex(0xFAFAFA),
                muted: hex(0x262626),
                muted_foreground: hex(0xA1A1A1),
                destructive: hex(0xFF6467),
                info: hex(0x51A2FF),
                success: hex(0x05DF72),
                warning: hex(0xFFB900),
                border: white().opacity(0.10),
                input: white().opacity(0.15),
                ring: hex(0x737373),
                charts: [0x338CED, 0xE76624, 0x00A888, 0xD28E05, 0xE24D8B].map(hex),
            },
        )
    }

    /// Default theme for a mode.
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    /// Makes this the active theme and redraws every window.
    pub fn apply(self, cx: &mut App) {
        cx.set_global(self);
        cx.refresh_windows();
    }

    /// Radius of small controls.
    pub fn radius_sm(&self) -> Pixels {
        self.radius * 0.8
    }

    /// Radius of cards and other surfaces.
    pub fn radius_xl(&self) -> Pixels {
        self.radius * 1.4
    }

    fn new(mode: ThemeMode, colors: ThemeColors) -> Self {
        Self {
            mode,
            font_family: "Geist".into(),
            mono_font_family: "Geist Mono".into(),
            radius: px(10.),
            colors,
        }
    }

    pub(crate) fn is_dark(&self) -> bool {
        self.mode == ThemeMode::Dark
    }

    /// Fill of outlined controls: see-through in light, slightly raised in dark.
    pub(crate) fn control_fill(&self) -> Hsla {
        if self.is_dark() {
            self.colors.input.opacity(0.3)
        } else {
            gpui::transparent_black()
        }
    }

    /// Fill of a [`Sidebar`](crate::Sidebar), which sets it apart from the page.
    pub(crate) fn sidebar_fill(&self) -> Hsla {
        if self.is_dark() {
            self.colors.card
        } else {
            self.colors.background.blend(self.colors.muted.opacity(0.5))
        }
    }

    /// Text of group labels in a [`Sidebar`](crate::Sidebar).
    pub(crate) fn sidebar_label(&self) -> Hsla {
        self.colors.foreground.opacity(0.7)
    }

    /// Color of a series by its place. Past the last one it is gray, not a color again.
    pub(crate) fn chart_color(&self, index: usize) -> Hsla {
        let colors = self.colors.charts;
        colors.get(index).copied().unwrap_or(self.colors.ring)
    }

    /// Soft fill behind destructive text.
    pub(crate) fn destructive_tint(&self) -> Hsla {
        self.tint(self.colors.destructive)
    }

    /// Soft fill behind text of the same `color`.
    pub(crate) fn tint(&self, color: Hsla) -> Hsla {
        color.opacity(if self.is_dark() { 0.2 } else { 0.1 })
    }
}

/// Access to the active theme from any context: `cx.theme()`.
pub trait ActiveTheme {
    /// The active theme. Panics if [`crate::init`] has not been called.
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Hsla) -> f32 {
        let channel = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let c = color.to_rgb();
        0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
    }

    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_contrast_meets_wcag_aa() {
        for theme in [Theme::light(), Theme::dark()] {
            let c = &theme.colors;
            let pairs = [
                ("foreground", c.foreground, c.background),
                ("card", c.card_foreground, c.card),
                ("popover", c.popover_foreground, c.popover),
                ("selected option", c.popover_foreground, c.muted),
                ("tooltip", c.background, c.foreground),
                ("muted", c.muted_foreground, c.background),
                ("muted on card", c.muted_foreground, c.card),
                ("primary", c.primary_foreground, c.primary),
                (
                    "primary hover",
                    c.primary_foreground,
                    c.background.blend(c.primary.opacity(0.8)),
                ),
                ("secondary", c.secondary_foreground, c.secondary),
                (
                    "sidebar label",
                    theme.sidebar_fill().blend(theme.sidebar_label()),
                    theme.sidebar_fill(),
                ),
                ("destructive", c.destructive, c.background),
                (
                    "destructive tint",
                    c.destructive,
                    c.background.blend(theme.destructive_tint()),
                ),
                ("info", c.info, c.background),
                ("info on card", c.info, c.card),
                ("info tint", c.info, c.background.blend(theme.tint(c.info))),
                ("success", c.success, c.background),
                ("success on card", c.success, c.card),
                (
                    "success tint",
                    c.success,
                    c.background.blend(theme.tint(c.success)),
                ),
                ("warning", c.warning, c.background),
                ("warning on card", c.warning, c.card),
                (
                    "warning tint",
                    c.warning,
                    c.background.blend(theme.tint(c.warning)),
                ),
            ];
            for (name, text, fill) in pairs {
                let ratio = contrast(text, fill);
                assert!(ratio >= 4.5, "{:?} {name}: {ratio:.2}", theme.mode);
            }
        }
    }

    #[test]
    fn mode_follows_the_system_appearance() {
        for (appearance, mode) in [
            (WindowAppearance::Light, ThemeMode::Light),
            (WindowAppearance::VibrantLight, ThemeMode::Light),
            (WindowAppearance::Dark, ThemeMode::Dark),
            (WindowAppearance::VibrantDark, ThemeMode::Dark),
        ] {
            assert_eq!(ThemeMode::from(appearance), mode);
            assert_eq!(Theme::for_mode(mode).mode, mode);
        }
    }

    #[test]
    fn radii_derive_from_the_base_radius() {
        let mut theme = Theme::light();
        theme.radius = px(0.);
        assert_eq!(theme.radius_sm(), px(0.));
        assert_eq!(theme.radius_xl(), px(0.));
    }
}
