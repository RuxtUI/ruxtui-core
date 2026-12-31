use std::sync::Arc;

use gpui::{
    AnyView, Context, Entity, Image, ImageFormat, IntoElement, ParentElement, Render, ScrollHandle,
    Styled, Window, div, img, point, prelude::*, px,
};
use ruxtui::{
    ActiveTheme, Badge, BadgeVariant, Button, ButtonVariant, IconName, ThemeMode, TitleBar, Toggle,
    WindowFrame, app_root,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

use crate::{
    examples::{COMPONENTS, SCREENS, overview::Overview},
    page::{Page, ScreenPage},
    theme_panel::ThemePanel,
};

/// Screens go apart from the components, because they only show them together.
const FIRST_SCREEN: usize = 1;
const FIRST_COMPONENT: usize = FIRST_SCREEN + SCREENS.len();

/// The logo in one color, for each theme.
struct Logo {
    white: Arc<Image>,
    black: Arc<Image>,
}

impl Logo {
    fn new() -> Self {
        let png = |bytes: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.into()));
        Self {
            white: png(include_bytes!("../assets/logo-white.png")),
            black: png(include_bytes!("../assets/logo-black.png")),
        }
    }
}

pub struct Showcase {
    /// The overview, then the screens and then the components.
    pages: Vec<(&'static str, AnyView)>,
    logo: Logo,
    selected: usize,
    scroll: ScrollHandle,
    theme_panel: Entity<ThemePanel>,
    customizing: bool,
}

impl Showcase {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut pages = vec![("Overview", cx.new(Overview::new).into())];
        pages.extend(SCREENS.iter().map(|screen| {
            let view = (screen.build)(cx);
            (screen.title, cx.new(|_| ScreenPage(view)).into())
        }));
        pages.extend(COMPONENTS.iter().map(|component| {
            (
                component.title,
                cx.new(|cx| Page::new(component, cx)).into(),
            )
        }));
        Self {
            pages,
            logo: Logo::new(),
            selected: 0,
            scroll: ScrollHandle::new(),
            theme_panel: cx.new(ThemePanel::new),
            customizing: true,
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index;
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = cx.theme().mode;
        let (next_mode, icon, label) = match mode {
            ThemeMode::Light => (ThemeMode::Dark, IconName::Moon, "Switch to dark theme"),
            ThemeMode::Dark => (ThemeMode::Light, IconName::Sun, "Switch to light theme"),
        };
        let logo = match mode {
            ThemeMode::Light => &self.logo.black,
            ThemeMode::Dark => &self.logo.white,
        };

        TitleBar::new("title-bar")
            .icon(img(logo.clone()).size(px(20.)))
            .title("RuxtUI")
            .child(
                Badge::new(concat!("v", env!("CARGO_PKG_VERSION")))
                    .variant(BadgeVariant::Secondary),
            )
            .trailing(
                div().debug_selector(|| "customize".into()).child(
                    Toggle::new("customize", "Theme")
                        .icon(IconName::Palette)
                        .size(ControlSize::Sm)
                        .pressed(self.customizing)
                        .on_change(cx.listener(|this, pressed: &bool, _, cx| {
                            this.customizing = *pressed;
                            cx.notify();
                        })),
                ),
            )
            .trailing(
                div().debug_selector(|| "theme".into()).child(
                    Button::icon_only("theme", label, icon)
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Sm)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.theme_panel
                                .update(cx, |panel, cx| panel.set_mode(next_mode, cx));
                        })),
                ),
            )
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().colors.muted_foreground;
        let heading = |title: &'static str| {
            div()
                .flex_none()
                .px(px(11.))
                .pt(space::LG)
                .pb(space::XS)
                .text_token(text::SM)
                .font_weight(weight::MEDIUM)
                .text_color(muted)
                .child(title)
        };
        let mut items = Vec::new();
        for (index, (name, _)) in self.pages.iter().enumerate() {
            match index {
                FIRST_SCREEN => items.push(heading("Examples")),
                FIRST_COMPONENT => items.push(heading("Components")),
                _ => {}
            }
            let selected = index == self.selected;
            let item = div().flex_none().debug_selector(|| (*name).into()).child(
                Button::new(*name, *name)
                    .variant(if selected {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .size(ControlSize::Sm)
                    .on_click(cx.listener(move |this, _, _, cx| this.select(index, cx))),
            );
            items.push(item);
        }

        div()
            .id("sidebar")
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .items_start()
            .gap(space::XS)
            .w(px(200.))
            .pl(space::LG)
            .py(space::XL)
            .children(items)
    }
}

impl Render for Showcase {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (_, page) = &self.pages[self.selected];
        let root = app_root(cx)
            .flex()
            .flex_col()
            .child(self.title_bar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(cx))
                    .child(
                        div()
                            .id("content")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .px(space::XL)
                            .pt(space::XL)
                            .pb(space::XXL)
                            .child(page.clone()),
                    )
                    .children(self.customizing.then(|| self.theme_panel.clone())),
            );
        WindowFrame::new(root)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext};

    use ruxtui::Theme;

    use super::*;

    fn open(cx: &mut TestAppContext) -> (gpui::Entity<Showcase>, &mut VisualTestContext) {
        cx.update(|cx| ruxtui::init(cx).unwrap());
        cx.add_window_view(|_, cx| Showcase::new(cx))
    }

    fn click(cx: &mut VisualTestContext, selector: &'static str) {
        let bounds = cx.debug_bounds(selector).expect("element was painted");
        cx.simulate_click(bounds.center(), Modifiers::default());
    }

    #[gpui::test]
    fn sidebar_opens_every_page(cx: &mut TestAppContext) {
        let (showcase, cx) = open(cx);
        let names: Vec<_> = showcase.read_with(cx, |showcase, _| {
            showcase.pages.iter().map(|(name, _)| *name).collect()
        });
        for (index, name) in names.into_iter().enumerate() {
            let height = cx.update(|window, _| window.viewport_size().height);
            let bounds = cx.debug_bounds(name).expect("element was painted");
            if bounds.bottom() > height {
                cx.simulate_event(ScrollEvent {
                    position: point(bounds.center().x, height / 2.),
                    delta: ScrollDelta::Pixels(point(px(0.), -height / 2.)),
                    ..Default::default()
                });
            }
            click(cx, name);
            assert_eq!(
                showcase.read_with(cx, |showcase, _| showcase.selected),
                index
            );
        }
    }

    #[test]
    fn components_come_after_the_screens() {
        assert_eq!(FIRST_COMPONENT, 7);
    }

    #[gpui::test]
    fn title_bar_toggles_the_theme(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        cx.update(|_, cx| Theme::light().apply(cx));
        cx.run_until_parked();
        for expected in [ThemeMode::Dark, ThemeMode::Light] {
            click(cx, "theme");
            assert_eq!(cx.update(|_, cx| cx.theme().mode), expected);
        }
    }

    #[gpui::test]
    fn title_bar_hides_the_theme_panel(cx: &mut TestAppContext) {
        let (showcase, cx) = open(cx);
        for expected in [false, true] {
            click(cx, "customize");
            assert_eq!(
                showcase.read_with(cx, |showcase, _| showcase.customizing),
                expected
            );
        }
    }
}
