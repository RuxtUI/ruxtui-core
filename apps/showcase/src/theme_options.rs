//! The choices of the theme panel, and the theme that they make. The page `/create` of the
//! website offers the same ones.

use std::hash::{BuildHasher as _, Hasher as _, RandomState};

use gpui::{Hsla, px, rgb};
use ruxtui::{Theme, ThemeColors, ThemeMode};

pub const MAX_RADIUS: f32 = 16.;
/// GPUI resolves this name to the interface font of each system.
pub const SYSTEM_FONT: &str = ".SystemUIFont";

/// Grays with a hint of a color, from the lightest to the darkest.
pub struct Base {
    pub name: &'static str,
    pub steps: [u32; 8],
}

const fn base(name: &'static str, steps: [u32; 8]) -> Base {
    Base { name, steps }
}

/// The first one is the palette of the library.
pub const BASES: [Base; 12] = [
    base(
        "Iron",
        [
            0xFAFAFA, 0xF5F5F5, 0xE5E5E5, 0xA1A1A1, 0x737373, 0x262626, 0x171717, 0x0A0A0A,
        ],
    ),
    base(
        "Sand",
        [
            0xFAFAF9, 0xF5F5F4, 0xE7E5E4, 0xA6A09B, 0x79716B, 0x292524, 0x1C1917, 0x0C0A09,
        ],
    ),
    base(
        "Steel",
        [
            0xFAFAFA, 0xF4F4F5, 0xE4E4E7, 0x9F9FA9, 0x71717B, 0x27272A, 0x18181B, 0x09090B,
        ],
    ),
    base(
        "Tide",
        [
            0xF8FAFC, 0xF1F5F9, 0xE2E8F0, 0x90A1B9, 0x62748E, 0x1D293D, 0x0F172B, 0x020618,
        ],
    ),
    base(
        "Storm",
        [
            0xF9FAFB, 0xF3F4F6, 0xE5E7EB, 0x99A1AF, 0x6A7282, 0x1E2939, 0x101828, 0x030712,
        ],
    ),
    base(
        "Frost",
        [
            0xF9FBFB, 0xF1F3F3, 0xE3E7E8, 0x9CA8AB, 0x67787C, 0x22292B, 0x161B1D, 0x090B0C,
        ],
    ),
    base(
        "Dusk",
        [
            0xFAFAFC, 0xF3F3F9, 0xE5E5F0, 0x9E9FB9, 0x6D6D8B, 0x26253A, 0x171628, 0x080814,
        ],
    ),
    base(
        "Plum",
        [
            0xFAFAFA, 0xF3F1F3, 0xE7E4E7, 0xA89EA9, 0x79697B, 0x2A212C, 0x1D161E, 0x0C090C,
        ],
    ),
    base(
        "Ember",
        [
            0xFCF9F9, 0xF8F2F1, 0xEEE3E3, 0xB39B9A, 0x836967, 0x352221, 0x231413, 0x100606,
        ],
    ),
    base(
        "Clay",
        [
            0xFBFAF9, 0xF3F1F1, 0xE8E4E3, 0xABA09C, 0x7C6D67, 0x2B2422, 0x1D1816, 0x0C0A09,
        ],
    ),
    base(
        "Moss",
        [
            0xFBFBF9, 0xF4F4F0, 0xE8E8E3, 0xABAB9C, 0x75755F, 0x2B2B22, 0x1D1D16, 0x0C0C09,
        ],
    ),
    base(
        "Pine",
        [
            0xF9FBFA, 0xF0F5F2, 0xE0E9E4, 0x92A79D, 0x5E776B, 0x1A2C24, 0x0C1C15, 0x030C07,
        ],
    ),
];

/// Primary colors, for the light and the dark mode.
pub const COLORS: [(&str, u32, u32); 17] = [
    ("Orange", 0xF15322, 0xF15322),
    ("Red", 0xDC2626, 0xEF4444),
    ("Amber", 0xF59E0B, 0xF59E0B),
    ("Yellow", 0xFACC15, 0xFACC15),
    ("Lime", 0x84CC16, 0x84CC16),
    ("Green", 0x22C55E, 0x22C55E),
    ("Emerald", 0x10B981, 0x10B981),
    ("Teal", 0x14B8A6, 0x14B8A6),
    ("Cyan", 0x06B6D4, 0x06B6D4),
    ("Sky", 0x0EA5E9, 0x0EA5E9),
    ("Blue", 0x2563EB, 0x3B82F6),
    ("Indigo", 0x4F46E5, 0x7075F7),
    ("Violet", 0x7C3AED, 0x8B5CF6),
    ("Purple", 0x9333EA, 0xA855F7),
    ("Fuchsia", 0xC026D3, 0xD946EF),
    ("Pink", 0xDB2777, 0xEC4899),
    ("Rose", 0xE11D48, 0xF43F5E),
];

#[derive(Clone, Copy, PartialEq)]
enum Lines {
    /// The ones of the library.
    Default,
    /// None around the cards.
    Hidden,
    /// This much of the text color.
    Mixed(f32),
    /// Mixed with the primary color.
    Primary,
}

#[derive(Clone, Copy, PartialEq)]
enum Surface {
    Default,
    /// The window takes the gray and the cards stay white.
    TintedWindow,
    PureWindow,
    /// The cards take the gray.
    FilledCard,
}

pub struct Style {
    pub name: &'static str,
    pub about: &'static str,
    pub radius: f32,
    lines: Lines,
    surface: Surface,
}

const fn style(
    name: &'static str,
    radius: f32,
    lines: Lines,
    surface: Surface,
    about: &'static str,
) -> Style {
    Style {
        name,
        about,
        radius,
        lines,
        surface,
    }
}

/// The first one is the look of the library.
pub const STYLES: [Style; 12] = {
    use Lines::{Default as Same, Hidden, Mixed, Primary};
    use Surface::{Default as Plain, FilledCard, PureWindow, TintedWindow};
    [
        style("Reef", 10., Same, Plain, "Soft lines and round corners"),
        style("Shell", 16., Same, Plain, "Buttons and fields like pills"),
        style(
            "Drift",
            12.,
            Hidden,
            TintedWindow,
            "Tinted window, cards with no lines",
        ),
        style(
            "Dune",
            14.,
            Mixed(0.14),
            TintedWindow,
            "Tinted window, cards with fine lines",
        ),
        style(
            "Pebble",
            12.,
            Hidden,
            FilledCard,
            "Cards filled with a soft gray",
        ),
        style("Fog", 8., Mixed(0.06), Plain, "Lines that you barely see"),
        style(
            "Rivet",
            4.,
            Mixed(0.28),
            Plain,
            "Small corners and clear lines",
        ),
        style("Anvil", 0., Mixed(0.5), Plain, "Square, with strong lines"),
        style("Paper", 0., Mixed(0.12), Plain, "Square, with fine lines"),
        style("Ink", 6., Mixed(1.), Plain, "Outlines in the text color"),
        style("Coal", 8., Mixed(0.2), PureWindow, "Pure black and white"),
        style("Coral", 12., Primary, Plain, "Lines in the primary color"),
    ]
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Primary {
    /// The one of the base.
    Base,
    /// Index in [`COLORS`].
    Listed(usize),
    Custom(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choices {
    /// Index in [`STYLES`].
    pub style: usize,
    /// Index in [`BASES`].
    pub base: usize,
    pub primary: Primary,
    pub radius: f32,
    pub font: String,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            style: 0,
            base: 0,
            primary: Primary::Base,
            radius: STYLES[0].radius,
            font: "Geist".into(),
        }
    }
}

fn channels(color: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| ((color >> shift) & 0xFF) as f32)
}

fn mix(from: u32, to: u32, amount: f32) -> u32 {
    channels(from)
        .into_iter()
        .zip(channels(to))
        .map(|(from, to)| (from + (to - from) * amount).round() as u32)
        .fold(0, |color, channel| (color << 8) | channel)
}

fn luminance(color: u32) -> f32 {
    let [red, green, blue] = channels(color).map(|channel| {
        let channel = channel / 255.;
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// Contrast ratio of WCAG, from 1 to 21.
pub fn contrast(first: u32, second: u32) -> f32 {
    let (first, second) = (luminance(first), luminance(second));
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

/// Reads a color such as `#F15322`, with or without the sign.
pub fn parse_hex(text: &str) -> Option<u32> {
    let digits = text.trim().trim_start_matches('#');
    (digits.len() == 6 && digits.chars().all(|digit| digit.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(digits, 16).ok())
        .flatten()
}

/// Colors that the choices set.
pub struct Palette {
    pub window: u32,
    pub card: u32,
    pub text: u32,
    pub muted: u32,
    pub muted_text: u32,
    pub primary: u32,
    pub on_primary: u32,
    on_secondary: u32,
    ring: u32,
    /// Without it, the lines keep the color of the built-in theme.
    line: Option<u32>,
    /// Lines of the controls, where they differ from the others.
    control_line: Option<u32>,
}

type Field = fn(&mut ThemeColors) -> &mut Hsla;

impl Palette {
    /// The fields of [`ThemeColors`] that it fills.
    fn fields(&self) -> Vec<(&'static str, u32, Field)> {
        macro_rules! fields {
            ($($name:ident: $color:expr),* $(,)?) => {
                vec![$((stringify!($name), $color, (|colors| &mut colors.$name) as Field)),*]
            };
        }
        let mut fields = fields![
            background: self.window,
            foreground: self.text,
            card: self.card,
            card_foreground: self.text,
            popover: self.card,
            popover_foreground: self.text,
            primary: self.primary,
            primary_foreground: self.on_primary,
            secondary: self.muted,
            secondary_foreground: self.on_secondary,
            muted: self.muted,
            muted_foreground: self.muted_text,
        ];
        if let Some(line) = self.line {
            fields.extend(fields![border: line, input: self.control_line.unwrap_or(line)]);
        }
        fields.extend(fields![ring: self.ring]);
        fields
    }
}

impl Choices {
    pub fn palette(&self, mode: ThemeMode) -> Palette {
        let dark = mode == ThemeMode::Dark;
        let style = &STYLES[self.style];
        let [s50, s100, s200, s400, s500, s800, s900, s950] = BASES[self.base].steps;
        let mut palette = if dark {
            Palette {
                window: s950,
                card: s900,
                text: s50,
                muted: s800,
                muted_text: s400,
                primary: s200,
                on_primary: s900,
                on_secondary: s50,
                ring: s500,
                line: None,
                control_line: None,
            }
        } else {
            Palette {
                window: 0xFFFFFF,
                card: 0xFFFFFF,
                text: s950,
                muted: s100,
                muted_text: s500,
                primary: s900,
                on_primary: s50,
                on_secondary: s900,
                ring: s400,
                line: Some(s200),
                control_line: None,
            }
        };

        if !dark && matches!(style.surface, Surface::TintedWindow | Surface::FilledCard) {
            palette.muted_text = mix(palette.muted_text, palette.text, 0.25);
        }
        match style.surface {
            Surface::Default => {}
            Surface::TintedWindow if dark => {}
            Surface::TintedWindow => {
                palette.window = palette.muted;
                // One step further, so that what is selected still shows on the window.
                palette.muted = mix(palette.muted, palette.text, 0.06);
            }
            Surface::PureWindow if dark => {
                palette.window = 0x000000;
                palette.card = mix(s950, 0x000000, 0.3);
                palette.text = 0xFFFFFF;
                palette.on_secondary = 0xFFFFFF;
            }
            Surface::PureWindow => palette.text = 0x000000,
            Surface::FilledCard => {
                palette.card = palette.muted;
                // One step further, so that what is muted still shows on a card.
                palette.muted = mix(palette.muted, palette.text, 0.08);
            }
        }

        let primary = match self.primary {
            Primary::Base => None,
            Primary::Listed(index) => {
                let (_, light, dark_color) = COLORS[index];
                Some(if dark { dark_color } else { light })
            }
            Primary::Custom(color) => Some(color),
        };
        if let Some(primary) = primary {
            palette.primary = primary;
            palette.ring = primary;
            palette.on_primary = if contrast(primary, 0xFFFFFF) >= contrast(primary, 0x0A0A0A) {
                0xFFFFFF
            } else {
                0x0A0A0A
            };
        }

        if style.lines == Lines::Hidden {
            // A field and a switch still need an edge on the card.
            palette.control_line = Some(mix(palette.muted, palette.text, 0.1));
        }
        match style.lines {
            Lines::Default => {}
            Lines::Hidden if dark && style.surface != Surface::FilledCard => {
                palette.line = Some(palette.card);
            }
            Lines::Hidden if style.surface == Surface::TintedWindow => {
                palette.line = Some(palette.window);
            }
            Lines::Hidden => palette.line = Some(palette.muted),
            Lines::Mixed(amount) => {
                palette.line = Some(mix(palette.window, palette.text, amount));
            }
            Lines::Primary => palette.line = Some(mix(palette.window, palette.primary, 0.4)),
        }
        palette
    }

    pub fn theme(&self, mode: ThemeMode) -> Theme {
        let mut theme = Theme::for_mode(mode);
        for (_, color, field) in self.palette(mode).fields() {
            *field(&mut theme.colors) = rgb(color).into();
        }
        theme.radius = px(self.radius);
        theme.font_family = self.font.clone().into();
        theme
    }

    /// Rust code that turns the built-in theme into this one. It leaves out what stays the
    /// same.
    pub fn code(&self, mode: ThemeMode) -> String {
        let mut built_in = Theme::for_mode(mode);
        let constructor = match mode {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        };
        let mut changes = Vec::new();
        let mut helpers = Vec::new();
        if built_in.font_family != self.font {
            changes.push(format!("theme.font_family = {:?}.into();", self.font));
        }
        if built_in.radius != px(self.radius) {
            helpers.push("px");
            changes.push(format!("theme.radius = px({}.);", self.radius));
        }
        for (name, color, field) in self.palette(mode).fields() {
            if *field(&mut built_in.colors) != rgb(color).into() {
                if !helpers.contains(&"rgb") {
                    helpers.push("rgb");
                }
                changes.push(format!("theme.colors.{name} = rgb(0x{color:06X}).into();"));
            }
        }
        if changes.is_empty() {
            return format!("use ruxtui::Theme;\n\nTheme::{constructor}().apply(cx);");
        }
        let gpui = match helpers.as_slice() {
            [] => String::new(),
            [helper] => format!("use gpui::{helper};\n"),
            helpers => format!("use gpui::{{{}}};\n", helpers.join(", ")),
        };
        format!(
            "{gpui}use ruxtui::Theme;\n\nlet mut theme = Theme::{constructor}();\n{}\ntheme.apply(cx);",
            changes.join("\n")
        )
    }

    /// Any style, base and color. It keeps the font, because most computers have hundreds.
    pub fn shuffled(&self) -> Self {
        let style = random(STYLES.len());
        let color = random(COLORS.len() + 1);
        Self {
            style,
            base: random(BASES.len()),
            primary: color.checked_sub(1).map_or(Primary::Base, Primary::Listed),
            radius: STYLES[style].radius,
            font: self.font.clone(),
        }
    }
}

/// The standard library seeds each `RandomState` in another way.
fn random(below: usize) -> usize {
    (RandomState::new().build_hasher().finish() % below as u64) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: [ThemeMode; 2] = [ThemeMode::Light, ThemeMode::Dark];

    #[test]
    fn starts_from_the_theme_of_the_library() {
        for mode in MODES {
            assert_eq!(Choices::default().theme(mode), Theme::for_mode(mode));
        }
        assert_eq!(
            Choices::default().code(ThemeMode::Dark),
            "use ruxtui::Theme;\n\nTheme::dark().apply(cx);"
        );
    }

    #[test]
    fn writes_only_what_changes() {
        let choices = Choices {
            primary: Primary::Custom(0x1D4ED8),
            radius: 6.,
            font: "Segoe UI".into(),
            ..Choices::default()
        };
        assert_eq!(
            choices.code(ThemeMode::Light),
            [
                "use gpui::{px, rgb};",
                "use ruxtui::Theme;",
                "",
                "let mut theme = Theme::light();",
                "theme.font_family = \"Segoe UI\".into();",
                "theme.radius = px(6.);",
                "theme.colors.primary = rgb(0x1D4ED8).into();",
                "theme.colors.primary_foreground = rgb(0xFFFFFF).into();",
                "theme.colors.ring = rgb(0x1D4ED8).into();",
                "theme.apply(cx);",
            ]
            .join("\n")
        );
    }

    #[test]
    fn keeps_text_readable_in_every_combination() {
        let primaries = || {
            (0..COLORS.len())
                .map(Primary::Listed)
                .chain([Primary::Base])
        };
        for mode in MODES {
            for style in 0..STYLES.len() {
                for base in 0..BASES.len() {
                    for primary in primaries() {
                        let choices = Choices {
                            style,
                            base,
                            primary,
                            ..Choices::default()
                        };
                        let palette = choices.palette(mode);
                        for (back, front) in [
                            (palette.window, palette.text),
                            (palette.window, palette.muted_text),
                            (palette.card, palette.muted_text),
                            (palette.primary, palette.on_primary),
                        ] {
                            assert!(contrast(back, front) >= 4.5, "{mode:?} {choices:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn controls_and_selections_stay_visible() {
        for mode in MODES {
            for (style, option) in STYLES.iter().enumerate() {
                let choices = Choices {
                    style,
                    ..Choices::default()
                };
                let colors = choices.theme(mode).colors;
                assert_ne!(colors.input, colors.card, "{mode:?} {}", option.name);
                assert_ne!(colors.muted, colors.card, "{mode:?} {}", option.name);
                assert_ne!(colors.muted, colors.background, "{mode:?} {}", option.name);
            }
        }
    }

    #[test]
    fn reads_colors_with_six_digits() {
        assert_eq!(parse_hex(" #f15322 "), Some(0xF15322));
        assert_eq!(parse_hex("0A0A0A"), Some(0x0A0A0A));
        for text in ["", "#fff", "#gggggg", "+12345"] {
            assert_eq!(parse_hex(text), None, "{text}");
        }
    }

    #[test]
    fn shuffles_into_another_theme() {
        let first = Choices::default();
        assert!((0..50).any(|_| first.shuffled() != first));
        let shuffled = first.shuffled();
        assert_eq!(shuffled.radius, STYLES[shuffled.style].radius);
    }
}
