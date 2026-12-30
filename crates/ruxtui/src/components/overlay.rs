use std::time::Duration;

use gpui::Animation;

/// Paint order of floating layers. A select or tooltip inside a dialog has to
/// appear above it.
pub(crate) const DIALOG_LAYER: usize = 1;
pub(crate) const POPUP_LAYER: usize = 2;
pub(crate) const TOOLTIP_LAYER: usize = 3;

pub(crate) fn fade_in() -> Animation {
    Animation::new(Duration::from_millis(100)).with_easing(gpui::ease_out_quint())
}
