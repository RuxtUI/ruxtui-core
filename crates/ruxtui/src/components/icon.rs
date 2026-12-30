use gpui::{App, Hsla, IntoElement, Rems, RenderOnce, Styled, Window, rems, svg};

macro_rules! icons {
    ($($(#[$doc:meta])* $name:ident => $file:literal,)*) => {
        /// Bundled [Lucide](https://lucide.dev) icons.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum IconName {
            $($(#[$doc])* $name,)*
        }

        impl IconName {
            /// Every bundled icon.
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            fn svg(self) -> &'static [u8] {
                match self {
                    $(Self::$name => include_bytes!(concat!("../../assets/icons/", $file)),)*
                }
            }
        }
    };
}

icons! {
    /// `arrow-right`
    ArrowRight => "arrow-right.svg",
    /// `arrow-up`
    ArrowUp => "arrow-up.svg",
    /// `check`
    Check => "check.svg",
    /// `chevron-down`
    ChevronDown => "chevron-down.svg",
    /// `circle-check`
    CircleCheck => "circle-check.svg",
    /// `git-branch`
    GitBranch => "git-branch.svg",
    /// `mail`
    Mail => "mail.svg",
    /// `moon`
    Moon => "moon.svg",
    /// `plus`
    Plus => "plus.svg",
    /// `search`
    Search => "search.svg",
    /// `sun`
    Sun => "sun.svg",
    /// `trash`
    Trash => "trash.svg",
    /// `x`
    X => "x.svg",
}

/// Vector icon. Takes the surrounding text color unless one is set.
///
/// ```
/// # use ruxtui::{Icon, IconName};
/// Icon::new(IconName::Check);
/// ```
#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: Rems,
    color: Option<Hsla>,
}

impl Icon {
    /// Creates a 16px icon.
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: rems(1.),
            color: None,
        }
    }

    /// Sets the width and height.
    pub fn size(mut self, size: Rems) -> Self {
        self.size = size;
        self
    }

    /// Sets the color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        svg()
            .data(self.name.svg())
            .flex_none()
            .size(self.size)
            .text_color(color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_inherit_color_and_share_the_lucide_grid() {
        for icon in IconName::ALL {
            let svg = std::str::from_utf8(icon.svg()).unwrap();
            assert!(svg.contains("viewBox=\"0 0 24 24\""), "{icon:?}");
            assert!(svg.contains("stroke=\"currentColor\""), "{icon:?}");
        }
    }
}
