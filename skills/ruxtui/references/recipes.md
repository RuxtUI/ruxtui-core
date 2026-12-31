# Recipes

Complete views, ready to adapt. Every block compiles against the library of this repository.

## A form with an error

The fields keep their own text. The view keeps the rest, and checks everything when the user sends it.

```rust
use gpui::{Context, Entity, Focusable, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{Button, Field, Input, Select, tokens::space};

const PLANS: [&str; 3] = ["Free", "Team", "Company"];

struct NewProject {
    name: Entity<Input>,
    plan: Option<usize>,
    error: Option<&'static str>,
}

impl NewProject {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            name: cx.new(|cx| Input::new("Name", cx).placeholder("Website")),
            plan: Some(0),
            error: None,
        }
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let is_empty = self.name.read(cx).value().trim().is_empty();
        self.error = is_empty.then_some("Enter a name for the project.");
        self.name
            .update(cx, |name, cx| name.set_invalid(is_empty, cx));
        cx.notify();
    }
}

impl Render for NewProject {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .w_full()
            .max_w(px(400.))
            .child(
                Field::new("name", "Name")
                    .target(self.name.focus_handle(cx))
                    .description("Shown to the whole team.")
                    .error(self.error)
                    .child(self.name.clone()),
            )
            .child(
                Field::new("plan", "Plan").child(
                    Select::new("plan-select", "Plan")
                        .options(PLANS)
                        .selected(self.plan)
                        .on_change(cx.listener(|this, plan: &usize, _, cx| {
                            this.plan = Some(*plan);
                            cx.notify();
                        })),
                ),
            )
            .child(
                Button::new("create", "Create project")
                    .on_click(cx.listener(|this, _, _, cx| this.create(cx))),
            )
    }
}
```

## Delete with a confirmation and a toast

The dialog is always in the tree, and `open` says whether it shows. `on_close` has no event, so it uses a weak entity.

```rust
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{Button, ButtonVariant, Dialog, IconName, Toast, ToastVariant};

#[derive(Default)]
struct Project {
    asks: bool,
}

impl Project {
    fn ask(&mut self, asks: bool, cx: &mut Context<Self>) {
        self.asks = asks;
        cx.notify();
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask(false, cx);
        Toast::new("Project deleted")
            .variant(ToastVariant::Success)
            .show(window, cx);
    }
}

impl Render for Project {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.weak_entity();
        div()
            .child(
                Button::new("ask", "Delete project")
                    .icon(IconName::Trash)
                    .variant(ButtonVariant::Destructive)
                    .on_click(cx.listener(|this, _, _, cx| this.ask(true, cx))),
            )
            .child(
                Dialog::new("delete", "Delete this project?")
                    .description("Its files are removed at once. This cannot be undone.")
                    .open(self.asks)
                    .on_close(move |_, cx| {
                        this.update(cx, |this, cx| this.ask(false, cx)).ok();
                    })
                    .action(
                        Button::new("keep", "Keep project")
                            .variant(ButtonVariant::Outline)
                            .on_click(cx.listener(|this, _, _, cx| this.ask(false, cx))),
                    )
                    .action(
                        Button::new("confirm", "Delete project")
                            .variant(ButtonVariant::Destructive)
                            .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx))),
                    ),
            )
    }
}
```

## A list with a menu on each row

The ids come from the data, so each row keeps its own menu and focus when the list changes.

```rust
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{
    Button, ButtonVariant, DropdownMenu, EmptyState, IconName, Item, MenuEntry, MenuList,
    tokens::space,
};

struct File {
    id: u64,
    name: String,
}

struct Files {
    files: Vec<File>,
}

impl Files {
    fn remove(&mut self, id: u64, cx: &mut Context<Self>) {
        self.files.retain(|file| file.id != id);
        cx.notify();
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.files.is_empty() {
            return EmptyState::new("No files yet")
                .description("Files that you add to the project show here.")
                .icon(IconName::File)
                .into_any_element();
        }
        let rows = self.files.iter().map(|file| {
            let id = file.id;
            let more = Button::icon_only(("more", id), "More actions", IconName::Ellipsis)
                .variant(ButtonVariant::Ghost);
            let menu = MenuList::new().item(
                MenuEntry::new("Delete")
                    .icon(IconName::Trash)
                    .destructive(true)
                    .on_click(cx.listener(move |this, _, _, cx| this.remove(id, cx))),
            );
            Item::new(("file", id), file.name.clone())
                .icon(IconName::File)
                .child(DropdownMenu::new(("menu", id), more).menu(menu))
        });
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .children(rows)
            .into_any_element()
    }
}
```

## Work in the background

Keep the `Task` in the view. When the view goes away, or the field gets another task, the work stops.

```rust
use std::path::PathBuf;

use gpui::{Context, IntoElement, Render, Task, Window, div, prelude::*};
use ruxtui::{Alert, AlertVariant, Button, Spinner};

#[derive(Default)]
struct Report {
    text: Option<Result<String, String>>,
    loading: Option<Task<()>>,
}

impl Report {
    fn load(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let read = cx
            .background_executor()
            .spawn(async move { std::fs::read_to_string(path).map_err(|error| error.to_string()) });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let text = read.await;
            this.update(cx, |this, cx| {
                this.text = Some(text);
                this.loading = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }
}

impl Render for Report {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.text {
            _ if self.loading.is_some() => Spinner::new("loading", "Opening the report").into_any_element(),
            Some(Ok(text)) => text.clone().into_any_element(),
            Some(Err(error)) => Alert::new("error", "The report did not open")
                .description(error.clone())
                .variant(AlertVariant::Destructive)
                .into_any_element(),
            None => Button::new("open", "Open the report")
                .on_click(cx.listener(|this, _, _, cx| this.load("report.txt".into(), cx)))
                .into_any_element(),
        };
        div().child(content)
    }
}
```

## A window with a sidebar

`app_root` fills the window. The page takes the rest of the width and is the only part that scrolls.

```rust
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{
    Heading, HeadingLevel, IconName, ScrollArea, Sidebar, SidebarGroup, SidebarItem, app_root,
    tokens::space,
};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Inbox,
    Projects,
}

struct Workspace {
    page: Page,
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let item = |id: &'static str, icon: IconName, page: Page| {
            SidebarItem::new(id, id)
                .icon(icon)
                .active(self.page == page)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page = page;
                    cx.notify();
                }))
        };
        let sidebar = Sidebar::new("navigation", "Main").groups([SidebarGroup::new("Workspace")
            .items([
                item("Inbox", IconName::Inbox, Page::Inbox),
                item("Projects", IconName::Folder, Page::Projects),
            ])]);
        let title = match self.page {
            Page::Inbox => "Inbox",
            Page::Projects => "Projects",
        };
        app_root(cx).flex().child(sidebar).child(
            ScrollArea::new("page", title).flex_1().min_w_0().child(
                div()
                    .p(space::XL)
                    .child(Heading::new("title", title).level(HeadingLevel::One)),
            ),
        )
    }
}
```

## Change the theme

Start from a ready theme, change what you need and apply it. Every window updates.

```rust
use gpui::{App, px, rgb};
use ruxtui::{Theme, ThemeMode};

fn use_brand(mode: ThemeMode, cx: &mut App) {
    let mut theme = Theme::for_mode(mode);
    theme.radius = px(6.);
    theme.colors.primary = rgb(0xF15322).into();
    theme.colors.primary_foreground = rgb(0x0A0A0A).into();
    theme.apply(cx);
}
```

A font of your own goes inside the program. Add its files once, after `ruxtui::init`, with `cx.text_system().add_fonts(vec![include_bytes!("../assets/fonts/Lora.ttf").into()])`, and set `theme.font_family`. Check that its license allows it.
