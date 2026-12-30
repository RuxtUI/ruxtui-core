use std::fmt;

use gpui::{App, Hsla, IntoElement, Rems, RenderOnce, Styled, Window, rems, svg};

/// Names a [Lucide](https://lucide.dev/icons) icon: `git-branch` is
/// `IconName::GitBranch`.
///
/// Every icon is a constant that carries its own drawing, so an application only
/// includes the icons it uses.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct IconName {
    name: &'static str,
    svg: &'static str,
}

impl IconName {
    /// The name in Lucide, such as `git-branch`.
    pub const fn name(self) -> &'static str {
        self.name
    }

    pub(crate) const fn svg(self) -> &'static [u8] {
        self.svg.as_bytes()
    }
}

impl fmt::Debug for IconName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("IconName").field(&self.name).finish()
    }
}

macro_rules! lucide {
    ($($icon:ident $name:literal $shapes:literal;)*) => {
        // Written like enum variants, so that `IconName::GitBranch` reads as a name.
        #[allow(non_upper_case_globals)]
        impl IconName {
            $(
                #[doc = concat!("`", $name, "`")]
                pub const $icon: Self = Self {
                    name: $name,
                    svg: concat!(
                        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                        $shapes,
                        "</svg>",
                    ),
                };
            )*

            /// Every icon. Using this list includes all of them in the application.
            pub const ALL: &[Self] = &[$(Self::$icon,)*];
        }
    };
}
mod lucide;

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
    fn names_follow_lucide() {
        assert_eq!(IconName::GitBranch.name(), "git-branch");
        assert_eq!(format!("{:?}", IconName::X), "IconName(\"x\")");
        assert!(IconName::ALL.contains(&IconName::ArrowDown01));
    }

    #[gpui::test]
    fn gpui_can_draw_every_icon(cx: &mut gpui::TestAppContext) {
        let renderer = cx.update(|cx| cx.svg_renderer());
        for icon in IconName::ALL {
            assert!(renderer.parse_svg(icon.svg()).is_ok(), "{icon:?}");
        }
    }
}
