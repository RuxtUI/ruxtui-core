//! Tokens that do not change with the theme: spacing, typography and heights.
//!
//! Measurements in `rem` follow `Window::set_rem_size`. Documented pixel values
//! assume the default rem of 16px.

use gpui::{FontWeight, Rems, Styled, rems};

const fn from_px(value: f32) -> Rems {
    rems(value / 16.)
}

/// Spacing scale, in multiples of 4px.
pub mod space {
    use super::{Rems, from_px};

    /// 4px
    pub const XS: Rems = from_px(4.);
    /// 8px
    pub const SM: Rems = from_px(8.);
    /// 12px
    pub const MD: Rems = from_px(12.);
    /// 16px
    pub const LG: Rems = from_px(16.);
    /// 24px
    pub const XL: Rems = from_px(24.);
    /// 40px
    pub const XXL: Rems = from_px(40.);
}

/// Font weights used by the library.
pub mod weight {
    use super::FontWeight;

    /// Body text.
    pub const REGULAR: FontWeight = FontWeight::NORMAL;
    /// Control labels and card titles.
    pub const MEDIUM: FontWeight = FontWeight::MEDIUM;
    /// Page headings.
    pub const SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;
}

/// Text size paired with its line height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSize {
    /// Font size.
    pub size: Rems,
    /// Line height.
    pub line_height: Rems,
}

/// Type scale.
pub mod text {
    use super::{TextSize, from_px};

    const fn token(size: f32, line_height: f32) -> TextSize {
        TextSize {
            size: from_px(size),
            line_height: from_px(line_height),
        }
    }

    /// 12/16px
    pub const XS: TextSize = token(12., 16.);
    /// 12.8/18px
    pub const SM: TextSize = token(12.8, 18.);
    /// 14/20px
    pub const BASE: TextSize = token(14., 20.);
    /// 16/24px
    pub const LG: TextSize = token(16., 24.);
    /// 30/36px
    pub const DISPLAY: TextSize = token(30., 36.);
}

/// Applies a [`TextSize`] to any styled element.
pub trait TextToken: Styled {
    /// Sets font size and line height together.
    fn text_token(self, token: TextSize) -> Self {
        self.text_size(token.size).line_height(token.line_height)
    }
}

impl<E: Styled> TextToken for E {}

/// Size of a control. A button and a text field of the same size line up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    /// 28px tall.
    Sm,
    /// 32px tall.
    #[default]
    Md,
    /// 36px tall.
    Lg,
}

impl ControlSize {
    /// Control height.
    pub const fn height(self) -> Rems {
        match self {
            Self::Sm => from_px(28.),
            Self::Md => from_px(32.),
            Self::Lg => from_px(36.),
        }
    }

    /// Control text.
    pub const fn text(self) -> TextSize {
        match self {
            Self::Sm => text::SM,
            Self::Md | Self::Lg => text::BASE,
        }
    }

    pub(crate) const PADDING: Rems = from_px(10.);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_sizes_grow_in_order() {
        let heights = [ControlSize::Sm, ControlSize::Md, ControlSize::Lg].map(ControlSize::height);
        assert_eq!(heights, [rems(1.75), rems(2.), rems(2.25)]);
    }

    #[test]
    fn control_text_fits_the_control() {
        for size in [ControlSize::Sm, ControlSize::Md, ControlSize::Lg] {
            assert!(size.text().line_height.0 < size.height().0);
        }
    }
}
