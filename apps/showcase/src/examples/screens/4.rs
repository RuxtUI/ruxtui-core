use gpui::{Context, Entity, Hsla, IntoElement, Render, Window, div, prelude::*, px, rgb};
use ruxtui::{
    ActiveTheme, IconName, Input, Kbd, Select, Settings, SettingsGroup, SettingsPage, SettingsRow,
    Slider, Switch, Theme, ThemeMode, Toggle, ToggleGroup, ToggleVariant, tokens::space,
};

const START: [&str; 3] = ["Last session", "Empty window", "Welcome page"];
const FONTS: [&str; 3] = ["Geist Mono", "JetBrains Mono", "Fira Code"];
/// Name, color and whether the text on it is dark.
const ACCENTS: [(&str, u32, bool); 6] = [
    ("Orange", 0xF15322, true),
    ("Blue", 0x257DE0, false),
    ("Green", 0x00B894, true),
    ("Yellow", 0xF2A600, true),
    ("Pink", 0xEE7FAC, true),
    ("Violet", 0x7C5CFC, false),
];

/// Settings that change the application at once, in pages with a search.
pub struct Preferences {
    page: usize,
    search: Entity<Input>,
    accent: Option<usize>,
    font_size: f32,
    font: usize,
    start: usize,
    compact: bool,
    autosave: bool,
    updates: bool,
}

impl Preferences {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            page: 0,
            search: cx.new(|cx| Input::new("Search settings", cx).placeholder("Search")),
            accent: None,
            font_size: 14.,
            font: 0,
            start: 0,
            compact: false,
            autosave: true,
            updates: true,
        }
    }

    fn apply(&self, mode: ThemeMode, cx: &mut Context<Self>) {
        let mut theme = Theme::for_mode(mode);
        if let Some((_, color, dark_text)) = self.accent.map(|index| ACCENTS[index]) {
            theme.colors.primary = rgb(color).into();
            theme.colors.primary_foreground =
                rgb(if dark_text { 0x0A0A0A } else { 0xFFFFFF }).into();
        }
        theme.apply(cx);
    }

    /// A small window with the colors of a mode, to pick it by sight.
    fn mode(
        &self,
        name: &'static str,
        mode: ThemeMode,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = Theme::for_mode(mode).colors;
        let theme = cx.theme();
        let selected = theme.mode == mode;
        let bar = |width: f32, color: Hsla| div().h(px(6.)).w(px(width)).rounded_full().bg(color);
        div()
            .id(name)
            .flex()
            .flex_col()
            .flex_1()
            .gap(space::SM)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.apply(mode, cx)))
            .child(
                div()
                    .flex()
                    .gap(space::SM)
                    .h(px(92.))
                    .p(space::SM)
                    .rounded(theme.radius)
                    .border_2()
                    .border_color(if selected {
                        theme.colors.primary
                    } else {
                        theme.colors.border
                    })
                    .bg(colors.background)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .w(px(44.))
                            .p(px(6.))
                            .rounded(px(5.))
                            .bg(colors.muted)
                            .child(bar(24., colors.muted_foreground))
                            .child(bar(30., colors.input))
                            .child(bar(20., colors.input)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(7.))
                            .py(px(6.))
                            .child(bar(60., colors.foreground))
                            .child(bar(88., colors.input))
                            .child(bar(74., colors.input))
                            .child(
                                div()
                                    .h(px(14.))
                                    .w(px(38.))
                                    .rounded(px(4.))
                                    .bg(cx.theme().colors.charts[1]),
                            ),
                    ),
            )
            .child(name)
    }

    fn accents(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (ring, background) = (cx.theme().colors.foreground, cx.theme().colors.background);
        let dots = ACCENTS
            .into_iter()
            .enumerate()
            .map(|(index, (name, color, _))| {
                let selected = self.accent == Some(index);
                div()
                    .id(name)
                    .p(px(2.))
                    .rounded_full()
                    .border_2()
                    .border_color(if selected { ring } else { background })
                    .cursor_pointer()
                    .child(div().size(px(20.)).rounded_full().bg(rgb(color)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.accent = Some(index);
                        let mode = cx.theme().mode;
                        this.apply(mode, cx);
                    }))
            });
        div().flex().gap(px(2.)).children(dots)
    }

    fn appearance(&self, cx: &mut Context<Self>) -> SettingsPage {
        let modes = div()
            .flex()
            .gap(space::MD)
            .w_full()
            .child(self.mode("Light", ThemeMode::Light, cx))
            .child(self.mode("Dark", ThemeMode::Dark, cx));
        let density = ToggleGroup::new("density", "Density")
            .variant(ToggleVariant::Outline)
            .items(
                [("Roomy", false), ("Compact", true)].map(|(name, compact)| {
                    Toggle::new(name, name)
                        .pressed(self.compact == compact)
                        .on_change(cx.listener(move |this, _, _, cx| {
                            this.compact = compact;
                            cx.notify();
                        }))
                }),
            );
        let size = Slider::new("size", "Font size")
            .range(11., 20.)
            .value(self.font_size)
            .on_change(cx.listener(|this, size: &f32, _, cx| {
                this.font_size = size.round();
                cx.notify();
            }));
        SettingsPage::new("Appearance")
            .icon(IconName::Palette)
            .description("How the application looks. Every window changes at once.")
            .groups([
                SettingsGroup::new("Theme").rows([
                    SettingsRow::new("Mode").child(div().w(px(330.)).child(modes)),
                    SettingsRow::new("Accent color")
                        .description("Buttons and selection.")
                        .child(self.accents(cx)),
                ]),
                SettingsGroup::new("Text").rows([
                    SettingsRow::new("Font size")
                        .description(format!("{} pixels", self.font_size))
                        .child(div().w(px(160.)).child(size)),
                    SettingsRow::new("Density").child(density),
                ]),
            ])
    }

    fn general(&self, cx: &mut Context<Self>) -> SettingsPage {
        let start = Select::new("start", "Open on start")
            .options(START)
            .selected(Some(self.start))
            .on_change(cx.listener(|this, index: &usize, _, cx| {
                this.start = *index;
                cx.notify();
            }));
        let autosave = Switch::new("autosave", "Autosave")
            .hide_label(true)
            .checked(self.autosave)
            .on_change(cx.listener(|this, on: &bool, _, cx| {
                this.autosave = *on;
                cx.notify();
            }));
        let updates = Switch::new("updates", "Install updates")
            .hide_label(true)
            .checked(self.updates)
            .on_change(cx.listener(|this, on: &bool, _, cx| {
                this.updates = *on;
                cx.notify();
            }));
        SettingsPage::new("General")
            .icon(IconName::Settings)
            .description("How the application starts and keeps your work.")
            .groups([SettingsGroup::new("Work").rows([
                SettingsRow::new("Open on start").child(div().w(px(180.)).child(start)),
                SettingsRow::new("Autosave")
                    .description("Saves a file when you leave it.")
                    .child(autosave),
                SettingsRow::new("Install updates")
                    .description("When you close the application.")
                    .child(updates),
            ])])
    }

    fn editor(&self, cx: &mut Context<Self>) -> SettingsPage {
        let font = Select::new("font", "Font")
            .options(FONTS)
            .selected(Some(self.font))
            .on_change(cx.listener(|this, index: &usize, _, cx| {
                this.font = *index;
                cx.notify();
            }));
        SettingsPage::new("Editor")
            .icon(IconName::CodeXml)
            .description("How code looks while you write it.")
            .groups([SettingsGroup::new("Code")
                .rows([SettingsRow::new("Font").child(div().w(px(180.)).child(font))])])
    }

    fn shortcuts() -> SettingsPage {
        SettingsPage::new("Shortcuts")
            .icon(IconName::Keyboard)
            .description("The keys of the actions you use the most.")
            .groups([SettingsGroup::new("Window").rows(
                [
                    ("Open a file", "secondary-o"),
                    ("Search", "secondary-k"),
                    ("Settings", "secondary-,"),
                ]
                .map(|(name, keys)| SettingsRow::new(name).child(Kbd::shortcut(keys))),
            )])
    }
}

impl Render for Preferences {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pages = [
            self.appearance(cx),
            self.general(cx),
            self.editor(cx),
            Self::shortcuts(),
        ];
        div().size_full().child(
            Settings::new("settings", "Settings")
                .search(self.search.clone())
                .page(self.page)
                .on_change(cx.listener(|this, page: &usize, _, cx| {
                    this.page = *page;
                    cx.notify();
                }))
                .pages(pages),
        )
    }
}