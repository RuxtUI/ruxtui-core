use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Entity, IntoElement, ParentElement, Rems, RenderOnce, Role,
    SharedString, Styled, Window, div, prelude::*, rems,
};

use super::{
    EmptyState, Heading, HeadingLevel, IconName, Input, InputGroup, ScrollArea, Sidebar,
    SidebarGroup, SidebarItem, search::Query,
};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

const CONTENT_WIDTH: Rems = rems(45.);
/// Under this width the control goes below the text of its row.
const TEXT_MIN_WIDTH: Rems = rems(12.);

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Screen with the settings of an application: its pages on the left and the settings of
/// the open page on the right.
///
/// It is controlled: the caller keeps which page is open. It fills its container. With a
/// [`search`](Self::search) field, typing shows the settings of every page that match.
///
/// ```
/// # use gpui::ParentElement;
/// # use ruxtui::{IconName, Settings, SettingsGroup, SettingsPage, SettingsRow, Switch};
/// Settings::new("settings", "Settings")
///     .page(0)
///     .on_change(|page, _window, _cx| println!("{page}"))
///     .pages([SettingsPage::new("General")
///         .icon(IconName::Settings)
///         .groups([SettingsGroup::new("Files").rows([SettingsRow::new("Autosave")
///             .description("Saves a file when you leave it.")
///             .child(Switch::new("autosave", "Autosave").hide_label(true))])])]);
/// ```
#[derive(IntoElement)]
pub struct Settings {
    id: ElementId,
    label: SharedString,
    page: usize,
    pages: Vec<SettingsPage>,
    search: Option<Entity<Input>>,
    empty_message: SharedString,
    on_change: Option<ChangeHandler>,
}

impl Settings {
    /// Creates a screen without pages. The `label` shows above the names of the pages.
    /// The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            page: 0,
            pages: Vec::new(),
            search: None,
            empty_message: "No settings found".into(),
            on_change: None,
        }
    }

    /// Sets the pages.
    pub fn pages(mut self, pages: impl IntoIterator<Item = SettingsPage>) -> Self {
        self.pages = pages.into_iter().collect();
        self
    }

    /// Sets which page is open, by its position in [`pages`](Self::pages).
    pub fn page(mut self, page: usize) -> Self {
        self.page = page;
        self
    }

    /// Shows this field above the pages, to search in all of them. Opening a page clears it.
    pub fn search(mut self, search: Entity<Input>) -> Self {
        self.search = Some(search);
        self
    }

    /// Text shown when no setting matches the search. By default it is "No settings found".
    pub fn empty_message(mut self, message: impl Into<SharedString>) -> Self {
        self.empty_message = message.into();
        self
    }

    /// Called with the position of the page that the user opens.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// Page of a [`Settings`] screen.
///
/// ```
/// # use ruxtui::{IconName, SettingsGroup, SettingsPage};
/// SettingsPage::new("Editor")
///     .icon(IconName::Pencil)
///     .description("How text looks while you edit it.")
///     .groups([SettingsGroup::new("Font")]);
/// ```
pub struct SettingsPage {
    title: SharedString,
    icon: Option<IconName>,
    description: Option<SharedString>,
    groups: Vec<SettingsGroup>,
}

impl SettingsPage {
    /// Creates an empty page.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            icon: None,
            description: None,
            groups: Vec::new(),
        }
    }

    /// Shows an icon before the name of the page in the list.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Adds a text under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the groups of settings.
    pub fn groups(mut self, groups: impl IntoIterator<Item = SettingsGroup>) -> Self {
        self.groups = groups.into_iter().collect();
        self
    }

    /// Hides the settings that do not match, and says whether any is left.
    fn filter(&mut self, query: &Query) -> bool {
        for group in &mut self.groups {
            for row in &mut group.rows {
                let texts = [&self.title, &group.title, &row.label]
                    .into_iter()
                    .chain(&row.description)
                    .chain(&row.keywords);
                row.is_hidden = !query.matches(texts.map(AsRef::as_ref));
            }
        }
        self.groups.iter().any(SettingsGroup::is_visible)
    }

    fn render(self, index: usize, is_result: bool, cx: &App) -> impl IntoElement + use<> {
        let level = if is_result {
            HeadingLevel::Four
        } else {
            HeadingLevel::Three
        };
        let groups: Vec<_> = self
            .groups
            .into_iter()
            .enumerate()
            .filter(|(_, group)| group.is_visible())
            .map(|(index, group)| group.render(index, cx).into_any_element())
            .collect();
        div()
            .id(index)
            .flex()
            .flex_col()
            .gap(space::XL)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::XS)
                    .child(Heading::new("title", self.title).level(level))
                    .children(self.description.filter(|_| !is_result).map(|description| {
                        div()
                            .text_color(cx.theme().colors.muted_foreground)
                            .child(description)
                    })),
            )
            .children(groups)
    }
}

/// Settings that go together, in a box with a title above it.
///
/// ```
/// # use ruxtui::{SettingsGroup, SettingsRow};
/// SettingsGroup::new("Updates").rows([SettingsRow::new("Channel")]);
/// ```
pub struct SettingsGroup {
    title: SharedString,
    rows: Vec<SettingsRow>,
}

impl SettingsGroup {
    /// Creates an empty group.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            rows: Vec::new(),
        }
    }

    /// Sets the settings.
    pub fn rows(mut self, rows: impl IntoIterator<Item = SettingsRow>) -> Self {
        self.rows = rows.into_iter().collect();
        self
    }

    fn is_visible(&self) -> bool {
        self.rows.iter().any(|row| !row.is_hidden)
    }

    fn render(self, index: usize, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let border = theme.colors.border;
        let rows: Vec<_> = self
            .rows
            .into_iter()
            .enumerate()
            .filter(|(_, row)| !row.is_hidden)
            .enumerate()
            .map(|(place, (index, row))| {
                row.render(index, cx)
                    .when(place > 0, |this| this.border_t_1().border_color(border))
            })
            .collect();
        div()
            .id(("group", index))
            .role(Role::Group)
            .aria_label(self.title.clone())
            .flex()
            .flex_col()
            .gap(space::SM)
            .child(div().font_weight(weight::MEDIUM).child(self.title))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(border)
                    .children(rows),
            )
    }
}

/// One setting: its name, what it does and the control that changes it.
///
/// Add the control with `.child(...)`. It goes to the right of the text, or below it when
/// there is no room. A [`Select`](super::Select) or an [`Input`] takes the width of its
/// container, so put it in a `div` with a width. A [`Switch`](super::Switch) does not need
/// to show its label here.
///
/// ```
/// # use gpui::{ParentElement, Styled, div, px};
/// # use ruxtui::{Select, SettingsRow};
/// SettingsRow::new("Line endings")
///     .description("Used for new files.")
///     .keywords(["crlf", "newline"])
///     .child(div().w(px(160.)).child(Select::new("eol", "Line endings").options(["LF", "CRLF"])));
/// ```
pub struct SettingsRow {
    label: SharedString,
    description: Option<SharedString>,
    keywords: Vec<SharedString>,
    disabled: bool,
    is_hidden: bool,
    children: Vec<AnyElement>,
}

impl SettingsRow {
    /// Creates a setting without a control.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            description: None,
            keywords: Vec::new(),
            disabled: false,
            is_hidden: false,
            children: Vec::new(),
        }
    }

    /// Adds a text under the name.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Other words that find this setting in a search.
    pub fn keywords<T: Into<SharedString>>(
        mut self,
        keywords: impl IntoIterator<Item = T>,
    ) -> Self {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    /// Dims the text, to match a disabled control.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn render(self, index: usize, cx: &App) -> gpui::Stateful<gpui::Div> {
        let selector = self.label.clone();
        div()
            .id(index)
            .role(Role::Group)
            .aria_label(self.label.clone())
            .when_some(self.description.clone(), |this, description| {
                this.aria_description(description)
            })
            .debug_selector(move || format!("ruxtui-settings-{selector}"))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::MD)
            .p(space::LG)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(TEXT_MIN_WIDTH)
                    .when(self.disabled, |this| this.opacity(0.5))
                    .child(div().font_weight(weight::MEDIUM).child(self.label))
                    .children(self.description.map(|description| {
                        div()
                            .text_color(cx.theme().colors.muted_foreground)
                            .child(description)
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .max_w_full()
                    .items_center()
                    .gap(space::SM)
                    .children(self.children),
            )
    }
}

impl ParentElement for SettingsRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Settings {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            page: open,
            on_change,
            search,
            ..
        } = self;
        let query = Query::new(
            search
                .as_ref()
                .map_or("", |search| search.read(cx).value().as_ref()),
        );
        let is_search = !query.is_empty();
        let pages: Vec<_> = self
            .pages
            .into_iter()
            .enumerate()
            .filter_map(|(index, mut page)| page.filter(&query).then_some((index, page)))
            .collect();

        let items: Vec<_> = pages
            .iter()
            .map(|(index, page)| {
                let index = *index;
                let item = SidebarItem::new(("page", index), page.title.clone())
                    .active(!is_search && index == open);
                let item = match page.icon {
                    Some(icon) => item.icon(icon),
                    None => item,
                };
                let (search, on_change) = (search.clone(), on_change.clone());
                item.on_click(move |_, window, cx| {
                    if let Some(search) = &search {
                        search.update(cx, |search, cx| search.set_value("", cx));
                    }
                    if let Some(handler) = &on_change {
                        handler(&index, window, cx);
                    }
                })
            })
            .collect();
        let mut sidebar = Sidebar::new("pages", self.label.clone())
            .groups([SidebarGroup::new(self.label.clone()).items(items)]);
        if let Some(search) = search {
            sidebar = sidebar.header(InputGroup::new(search).leading(IconName::Search));
        }

        let shown: Vec<_> = pages
            .into_iter()
            .filter(|(index, _)| is_search || *index == open)
            .map(|(index, page)| page.render(index, is_search, cx).into_any_element())
            .collect();
        let content = if shown.is_empty() && is_search {
            EmptyState::new(self.empty_message)
                .icon(IconName::Search)
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(space::XXL)
                .w_full()
                .max_w(CONTENT_WIDTH)
                .mx_auto()
                .p(space::XL)
                .children(shown)
                .into_any_element()
        };
        // Each page starts at its top.
        let place = if is_search { usize::MAX } else { open };

        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label.clone())
            .flex()
            .size_full()
            .overflow_hidden()
            .text_token(text::BASE)
            .text_color(cx.theme().colors.foreground)
            .child(sidebar)
            .child(
                ScrollArea::new(("content", place), self.label)
                    .flex_1()
                    .min_w_0()
                    .child(content),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::{
        Switch,
        components::testing::{click, draw, press, size_of},
    };

    fn open<'a>(
        cx: &'a mut TestAppContext,
        width: f32,
        page: &Rc<Cell<usize>>,
    ) -> (Entity<Input>, &'a mut VisualTestContext) {
        let search = cx.update(|cx| {
            crate::init(cx).unwrap();
            cx.new(|cx| Input::new("Search settings", cx))
        });
        let (page, field) = (page.clone(), search.clone());
        let cx = draw(cx, move || {
            let changed = page.clone();
            div().w(px(width)).h(px(400.)).child(
                Settings::new("settings", "Settings")
                    .search(field.clone())
                    .page(page.get())
                    .on_change(move |index, window, _| {
                        changed.set(*index);
                        window.refresh();
                    })
                    .pages([
                        SettingsPage::new("General")
                            .icon(IconName::Settings)
                            .description("The basics")
                            .groups([SettingsGroup::new("Files").rows([
                                SettingsRow::new("Autosave")
                                    .description("Saves a file when you leave it.")
                                    .child(Switch::new("autosave", "Autosave").hide_label(true)),
                                SettingsRow::new("Encoding")
                                    .keywords(["utf"])
                                    .disabled(true),
                            ])]),
                        SettingsPage::new("Editor").groups([SettingsGroup::new("Font")
                            .rows([SettingsRow::new("Size"), SettingsRow::new("Família")])]),
                    ]),
            )
        });
        (search, cx)
    }

    fn type_in(search: &Entity<Input>, text: &'static str, cx: &mut VisualTestContext) {
        search.update(cx, |search, cx| search.set_value(text, cx));
        cx.run_until_parked();
    }

    fn rows(cx: &mut VisualTestContext) -> Vec<&'static str> {
        [
            ("ruxtui-settings-Autosave", "Autosave"),
            ("ruxtui-settings-Encoding", "Encoding"),
            ("ruxtui-settings-Size", "Size"),
            ("ruxtui-settings-Família", "Família"),
        ]
        .into_iter()
        .filter_map(|(selector, name)| cx.debug_bounds(selector).map(|_| name))
        .collect()
    }

    #[gpui::test]
    fn shows_only_the_open_page(cx: &mut TestAppContext) {
        let page = Rc::default();
        let (_, cx) = open(cx, 800., &page);
        assert_eq!(rows(cx), ["Autosave", "Encoding"]);

        click(cx, "ruxtui-sidebar-Editor");
        cx.run_until_parked();
        assert_eq!(page.get(), 1);
        assert_eq!(rows(cx), ["Size", "Família"]);
    }

    #[gpui::test]
    fn opens_a_page_with_the_keyboard(cx: &mut TestAppContext) {
        let page = Rc::default();
        let (_, cx) = open(cx, 800., &page);
        press(cx, "tab tab tab enter");
        assert_eq!(page.get(), 1);
    }

    #[gpui::test]
    fn searches_every_page(cx: &mut TestAppContext) {
        let page = Rc::default();
        let (search, cx) = open(cx, 800., &page);
        type_in(&search, "familia", cx);
        assert_eq!(rows(cx), ["Família"]);
        assert!(cx.debug_bounds("ruxtui-sidebar-General").is_none());

        for (query, expected) in [
            ("leave", vec!["Autosave"]),
            ("utf", vec!["Encoding"]),
            ("files", vec!["Autosave", "Encoding"]),
            ("editor", vec!["Size", "Família"]),
            ("nothing", vec![]),
        ] {
            type_in(&search, query, cx);
            assert_eq!(rows(cx), expected, "{query}");
        }
    }

    #[gpui::test]
    fn opening_a_page_ends_the_search(cx: &mut TestAppContext) {
        let page = Rc::default();
        let (search, cx) = open(cx, 800., &page);
        type_in(&search, "size", cx);
        click(cx, "ruxtui-sidebar-Editor");
        cx.run_until_parked();
        assert_eq!(page.get(), 1);
        assert_eq!(search.read_with(cx, |search, _| search.value().clone()), "");
        assert_eq!(rows(cx), ["Size", "Família"]);
    }

    #[gpui::test]
    fn a_narrow_row_puts_the_control_below(cx: &mut TestAppContext) {
        let page = Rc::default();
        let (_, wide) = open(cx, 900., &page);
        let (_, beside) = size_of(wide, "ruxtui-settings-Autosave");
        let (_, narrow) = open(cx, 500., &page);
        let (_, below) = size_of(narrow, "ruxtui-settings-Autosave");
        assert!(below > beside, "{below} > {beside}");
    }
}
