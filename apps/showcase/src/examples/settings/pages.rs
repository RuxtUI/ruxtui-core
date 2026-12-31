use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{
    ActiveTheme, IconName, Input, Select, Settings, SettingsGroup, SettingsPage, SettingsRow,
    Switch,
};

const START: [&str; 3] = ["Last session", "Empty window", "Welcome page"];
const FONTS: [&str; 3] = ["Geist Mono", "JetBrains Mono", "Fira Code"];

pub struct Example {
    page: usize,
    search: Entity<Input>,
    start: usize,
    font: usize,
    autosave: bool,
    updates: bool,
    ligatures: bool,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            page: 0,
            search: cx.new(|cx| Input::new("Search settings", cx).placeholder("Search")),
            start: 0,
            font: 0,
            autosave: true,
            updates: true,
            ligatures: false,
        }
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
            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                this.autosave = *checked;
                cx.notify();
            }));
        let updates = Switch::new("updates", "Install updates")
            .hide_label(true)
            .checked(self.updates)
            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                this.updates = *checked;
                cx.notify();
            }));
        SettingsPage::new("General")
            .icon(IconName::Settings)
            .description("How the application starts and keeps your work.")
            .groups([
                SettingsGroup::new("Window").rows([SettingsRow::new("Open on start")
                    .description("What you see first.")
                    .child(div().w(px(160.)).child(start))]),
                SettingsGroup::new("Files").rows([
                    SettingsRow::new("Autosave")
                        .description("Saves a file when you leave it.")
                        .child(autosave),
                    SettingsRow::new("Install updates")
                        .description("In the background, when you close the application.")
                        .keywords(["version", "upgrade"])
                        .child(updates),
                ]),
            ])
    }

    fn editor(&self, cx: &mut Context<Self>) -> SettingsPage {
        let font = Select::new("font", "Font")
            .options(FONTS)
            .selected(Some(self.font))
            .on_change(cx.listener(|this, index: &usize, _, cx| {
                this.font = *index;
                cx.notify();
            }));
        let ligatures = Switch::new("ligatures", "Ligatures")
            .hide_label(true)
            .checked(self.ligatures)
            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                this.ligatures = *checked;
                cx.notify();
            }));
        SettingsPage::new("Editor")
            .icon(IconName::Pencil)
            .description("How code looks while you write it.")
            .groups([SettingsGroup::new("Text").rows([
                SettingsRow::new("Font").child(div().w(px(160.)).child(font)),
                SettingsRow::new("Ligatures")
                    .description("Joins symbols such as arrows.")
                    .child(ligatures),
            ])])
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pages = [self.general(cx), self.editor(cx)];
        div()
            .w_full()
            .max_w(px(760.))
            .h(px(440.))
            .border_1()
            .border_color(cx.theme().colors.border)
            .child(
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

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn opens_the_page_of_the_editor(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        activate(cx, 3);
        assert_eq!(example.read_with(cx, |example, _| example.page), 1);
    }
}
