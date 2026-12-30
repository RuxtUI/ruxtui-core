use gpui::{
    App, IntoElement, Keystroke, OperatingSystem, RenderOnce, SharedString, Styled, Window, div,
    prelude::*, rems,
};

use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

/// Keyboard key or shortcut.
///
/// It only shows the keys. The application binds the action.
///
/// ```
/// # use ruxtui::Kbd;
/// Kbd::new("Esc");
/// // Ctrl K, or ⌘ K on a Mac.
/// Kbd::shortcut("secondary-k");
/// ```
#[derive(IntoElement)]
pub struct Kbd {
    keys: Keys,
}

enum Keys {
    One(SharedString),
    Shortcut(SharedString),
}

impl Kbd {
    /// Shows one key, with the text as given.
    pub fn new(key: impl Into<SharedString>) -> Self {
        Self {
            keys: Keys::One(key.into()),
        }
    }

    /// Shows a shortcut written like a GPUI key binding, such as `ctrl-shift-p`,
    /// with the key names of the user's system. `secondary` is Command on a Mac and
    /// Ctrl on the others. Text that is not a valid binding is shown as given.
    pub fn shortcut(binding: impl Into<SharedString>) -> Self {
        Self {
            keys: Keys::Shortcut(binding.into()),
        }
    }
}

fn names(binding: &SharedString, os: OperatingSystem) -> Vec<SharedString> {
    let Ok(Keystroke { modifiers, key, .. }) = Keystroke::parse_with_os(binding, os) else {
        return vec![binding.clone()];
    };
    let mac = os == OperatingSystem::Mac;
    let platform = match os {
        OperatingSystem::Mac => "⌘",
        OperatingSystem::Windows => "Win",
        _ => "Super",
    };
    let modifiers = [
        (modifiers.function, "Fn"),
        (modifiers.control, if mac { "⌃" } else { "Ctrl" }),
        (modifiers.alt, if mac { "⌥" } else { "Alt" }),
        (modifiers.shift, if mac { "⇧" } else { "Shift" }),
        (modifiers.platform, platform),
    ];
    modifiers
        .into_iter()
        .filter(|(pressed, _)| *pressed)
        .map(|(_, name)| name.into())
        .chain([key_name(&key)])
        .collect()
}

/// The shortcut in one piece of text, as the menus of the system write it.
pub(super) fn text(binding: &SharedString, os: OperatingSystem) -> SharedString {
    let separator = if os == OperatingSystem::Mac { "" } else { "+" };
    names(binding, os).join(separator).into()
}

fn key_name(key: &str) -> SharedString {
    let name = match key {
        "up" => "↑",
        "down" => "↓",
        "left" => "←",
        "right" => "→",
        "escape" => "Esc",
        "pageup" => "Page Up",
        "pagedown" => "Page Down",
        _ => {
            let mut letters = key.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            return first.chain(letters).collect::<String>().into();
        }
    };
    name.into()
}

impl RenderOnce for Kbd {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let keys = match self.keys {
            Keys::One(key) => vec![key],
            Keys::Shortcut(binding) => names(&binding, cx.platform_info().os),
        };
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .gap(space::XS)
            .children(keys.into_iter().map(|key| {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(rems(1.25))
                    .min_w(rems(1.25))
                    .px(space::XS)
                    .rounded(theme.radius * 0.6)
                    .bg(theme.colors.muted)
                    .text_color(theme.colors.muted_foreground)
                    .text_token(text::XS)
                    .font_weight(weight::MEDIUM)
                    .whitespace_nowrap()
                    .child(key)
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{draw, measure};

    #[test]
    fn names_keys_like_the_system_does() {
        let shown = |binding: &'static str, os| names(&binding.into(), os).join(" ");
        assert_eq!(shown("secondary-k", OperatingSystem::Windows), "Ctrl K");
        assert_eq!(shown("secondary-k", OperatingSystem::Mac), "⌘ K");
        assert_eq!(shown("ctrl-alt-shift-p", OperatingSystem::Mac), "⌃ ⌥ ⇧ P");
        assert_eq!(shown("cmd-pageup", OperatingSystem::Windows), "Win Page Up");
        assert_eq!(shown("cmd-l", OperatingSystem::Linux), "Super L");
        assert_eq!(shown("escape", OperatingSystem::Linux), "Esc");
        assert_eq!(shown("fn-enter", OperatingSystem::Mac), "Fn Enter");
        for (key, arrow) in [("up", "↑"), ("down", "↓"), ("left", "←"), ("right", "→")] {
            assert_eq!(shown(key, OperatingSystem::Windows), arrow);
        }
        assert_eq!(shown("pagedown", OperatingSystem::Mac), "Page Down");
        assert_eq!(shown("not-a-key", OperatingSystem::Windows), "not-a-key");
    }

    #[test]
    fn writes_a_shortcut_like_the_menus_of_the_system() {
        let shown = |binding: &'static str, os| text(&binding.into(), os);
        assert_eq!(shown("secondary-shift-s", OperatingSystem::Mac), "⇧⌘S");
        assert_eq!(
            shown("secondary-shift-s", OperatingSystem::Windows),
            "Ctrl+Shift+S"
        );
        assert_eq!(shown("f2", OperatingSystem::Linux), "F2");
    }

    #[gpui::test]
    fn one_letter_is_a_square(cx: &mut TestAppContext) {
        let one = measure(draw(cx, || Kbd::new("I")));
        assert_eq!(one, (20., 20.));
        let two = measure(draw(cx, || Kbd::shortcut("ctrl-i")));
        assert!(two.0 > 40. && two.1 == 20.);
    }
}
