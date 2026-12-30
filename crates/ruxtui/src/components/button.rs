use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, FocusHandle, Hsla, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, SharedString, StyleRefinement, Styled, Window, div,
    prelude::*, px, rems, transparent_black,
};

use super::{Icon, IconName, focus, spinner};
use crate::{
    ActiveTheme, Theme,
    tokens::{ControlSize, TextToken as _, weight},
};

/// Appearance of a [`Button`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// The main action on the screen.
    #[default]
    Primary,
    /// Supporting action.
    Secondary,
    /// Supporting action with an outline.
    Outline,
    /// Quiet action, with no background at rest.
    Ghost,
    /// Action that deletes or cannot be undone.
    Destructive,
    /// Action that reads as a text link.
    Link,
}

/// Position of a button in a [`ButtonGroup`](super::ButtonGroup), where only the
/// outer corners are round.
#[derive(Clone, Copy)]
pub(super) struct Joined {
    pub first: bool,
    pub last: bool,
}

impl Joined {
    fn corners<E: Styled>(self, element: E, radius: Pixels) -> E {
        let left = if self.first { radius } else { px(0.) };
        let right = if self.last { radius } else { px(0.) };
        element.rounded_l(left).rounded_r(right)
    }
}

struct Colors {
    fill: Hsla,
    hover: Hsla,
    foreground: Hsla,
    border: Hsla,
}

impl ButtonVariant {
    fn colors(self, theme: &Theme) -> Colors {
        let c = &theme.colors;
        let none = transparent_black();
        let dark = theme.is_dark();
        let (fill, hover, foreground, border) = match self {
            Self::Primary => (
                c.primary,
                c.primary.opacity(0.8),
                c.primary_foreground,
                none,
            ),
            Self::Secondary => (
                c.secondary,
                c.secondary.blend(c.foreground.opacity(0.05)),
                c.secondary_foreground,
                none,
            ),
            Self::Outline if dark => (
                theme.control_fill(),
                c.input.opacity(0.5),
                c.foreground,
                c.input,
            ),
            Self::Outline => (c.background, c.muted, c.foreground, c.border),
            Self::Ghost => (
                none,
                c.muted.opacity(if dark { 0.5 } else { 1. }),
                c.foreground,
                none,
            ),
            Self::Destructive => (
                theme.destructive_tint(),
                c.destructive.opacity(if dark { 0.3 } else { 0.2 }),
                c.destructive,
                none,
            ),
            Self::Link => (none, none, c.primary, none),
        };
        Colors {
            fill,
            hover,
            foreground,
            border,
        }
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Button activated by click, Enter or Space.
///
/// The label is both the accessible name and the visible content. Children added
/// with `.child(...)` replace the label on screen.
///
/// [`Styled`] methods adjust the button, for example `.w_full()`.
///
/// ```
/// # use ruxtui::{Button, ButtonVariant, IconName, tokens::ControlSize};
/// Button::new("delete", "Delete")
///     .icon(IconName::Trash)
///     .variant(ButtonVariant::Destructive)
///     .size(ControlSize::Sm)
///     .on_click(|_, _window, _cx| { /* ... */ });
/// ```
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    pub(super) label: SharedString,
    icon: Option<IconName>,
    trailing_icon: Option<IconName>,
    pub(super) icon_only: bool,
    children: Vec<AnyElement>,
    pub(super) variant: ButtonVariant,
    pub(super) size: ControlSize,
    pub(super) disabled: bool,
    pub(super) loading: bool,
    /// Whether another button shows the spinner while this one is loading.
    pub(super) hides_spinner: bool,
    on_click: Option<ClickHandler>,
    style: StyleRefinement,
    pub(super) joined: Option<Joined>,
    /// Whether the popup it opens is showing, for a button that has one.
    pub(super) expanded: Option<bool>,
    /// Handle from a component that decides whether Tab stops here.
    pub(super) focus: Option<FocusHandle>,
    /// Shortcut that screen readers announce, with the key names of the system.
    pub(super) keyshortcuts: Option<SharedString>,
}

impl Button {
    /// Creates a medium primary button. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            trailing_icon: None,
            icon_only: false,
            children: Vec::new(),
            variant: ButtonVariant::default(),
            size: ControlSize::default(),
            disabled: false,
            loading: false,
            hides_spinner: false,
            on_click: None,
            style: StyleRefinement::default(),
            joined: None,
            expanded: None,
            focus: None,
            keyshortcuts: None,
        }
    }

    /// Creates a square button that shows only an icon. Screen readers announce
    /// `label`.
    pub fn icon_only(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        icon: IconName,
    ) -> Self {
        Self {
            icon_only: true,
            ..Self::new(id, label).icon(icon)
        }
    }

    /// Shows an icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows an icon after the label.
    pub fn trailing_icon(mut self, icon: IconName) -> Self {
        self.trailing_icon = Some(icon);
        self
    }

    /// Sets the appearance.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// When disabled, it takes neither focus nor clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// While loading, a spinner takes the place of the icon and clicks are ignored.
    /// It keeps the focus, so keyboard users do not lose their place.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Called on click, or on Enter or Space while focused.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = self
            .focus
            .unwrap_or_else(|| focus::handle(&self.id, window, cx));
        let focus_visible = !self.disabled && focus::is_visible(&focus, window);
        let theme = cx.theme();
        let mut colors = self.variant.colors(theme);
        if self.expanded == Some(true)
            && matches!(self.variant, ButtonVariant::Outline | ButtonVariant::Ghost)
        {
            colors.fill = theme.colors.muted;
        }
        let ring = theme.colors.ring;
        let radius = match self.size {
            ControlSize::Sm => theme.radius_sm(),
            ControlSize::Md | ControlSize::Lg => theme.radius,
        };
        let icon_size = match self.size {
            ControlSize::Sm => rems(0.875),
            ControlSize::Md | ControlSize::Lg => rems(1.),
        };
        let is_link = self.variant == ButtonVariant::Link;

        let mut button = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label.clone())
            .when_some(self.expanded, |this, expanded| this.aria_expanded(expanded))
            .when_some(self.keyshortcuts, |this, keys| this.aria_keyshortcuts(keys))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(rems(0.375))
            .h(self.size.height())
            .map(|this| {
                if self.icon_only {
                    this.w(self.size.height())
                } else {
                    this.px(ControlSize::PADDING)
                }
            })
            .rounded(radius)
            .border_1()
            .border_color(if focus_visible { ring } else { colors.border })
            .bg(colors.fill)
            .text_color(colors.foreground)
            .text_token(self.size.text())
            .font_weight(weight::MEDIUM)
            .whitespace_nowrap()
            .map(|this| {
                if self.disabled {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                let this = focus::track(this, &focus, cx);
                if self.loading {
                    return this.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
                }
                this.cursor_pointer()
                    .hover(|style| {
                        let style = style.bg(colors.hover);
                        if is_link { style.underline() } else { style }
                    })
                    .active(|style| style.top(px(1.)))
                    .when_some(self.on_click, |this, handler| this.on_click(handler))
            });
        if let Some(joined) = self.joined {
            button = joined.corners(button, radius);
            if !joined.first {
                button = if self.variant == ButtonVariant::Outline {
                    button.border_l_0()
                } else {
                    button.ml(px(1.))
                };
            }
        }
        button.style().refine(&self.style);

        let icon = |name: IconName| Icon::new(name).size(icon_size);
        button
            .when(focus_visible, |this| {
                this.child(match self.joined {
                    Some(joined) => joined.corners(focus::inner_ring(ring), radius),
                    None => focus::ring(ring.opacity(0.5), radius),
                })
            })
            .map(|this| {
                if self.loading && !self.hides_spinner {
                    this.child(spinner::indicator(icon_size, colors.foreground))
                } else {
                    this.children(self.icon.map(icon))
                }
            })
            .map(|this| {
                if !self.children.is_empty() {
                    this.children(self.children)
                } else if self.icon_only {
                    this
                } else {
                    this.child(self.label)
                }
            })
            .children(self.trailing_icon.map(icon))
    }
}
