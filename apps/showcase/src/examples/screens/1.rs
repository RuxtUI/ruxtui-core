use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, Render, Window, div, prelude::*, px,
};
use ruxtui::{
    ActiveTheme, Badge, BadgeVariant, Button, ButtonVariant, Checkbox, Diff, Icon, IconName,
    InputChange, ScrollArea, StatusBar, StatusBarItem, Tabs, Textarea, Toolbar, ToolbarItem,
    tokens::{ControlSize, space},
};

struct File {
    name: &'static str,
    folder: &'static str,
    /// The letter that Git shows: modified, added or deleted.
    state: char,
    added: usize,
    removed: usize,
    before: &'static str,
    after: &'static str,
}

const FILES: [File; 5] = [
    File {
        name: "cart.rs",
        folder: "src/shop",
        state: 'M',
        added: 11,
        removed: 4,
        before: r#"use crate::{Item, Money};

/// The items that a customer picked.
#[derive(Default)]
pub struct Cart {
    items: Vec<Item>,
}

impl Cart {
    pub fn add(&mut self, item: Item) {
        self.items.push(item);
    }

    pub fn total(&self) -> Money {
        let mut total = Money::ZERO;
        for item in &self.items {
            total = total + item.price;
        }
        total
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
"#,
        after: r#"use crate::{Coupon, Item, Money};

/// The items that a customer picked.
#[derive(Default)]
pub struct Cart {
    items: Vec<Item>,
    coupon: Option<Coupon>,
}

impl Cart {
    pub fn add(&mut self, item: Item) {
        self.items.push(item);
    }

    /// The price of every item, less the coupon.
    pub fn total(&self) -> Money {
        let total = self.items.iter().map(|item| item.price).sum();
        match &self.coupon {
            Some(coupon) => coupon.apply(total),
            None => total,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
"#,
    },
    File {
        name: "coupon.rs",
        folder: "src/shop",
        state: 'A',
        added: 13,
        removed: 0,
        before: "",
        after: r#"use crate::Money;

/// A discount in percent.
pub struct Coupon {
    pub code: String,
    pub percent: u8,
}

impl Coupon {
    pub fn apply(&self, total: Money) -> Money {
        total - total * self.percent / 100
    }
}
"#,
    },
    File {
        name: "lib.rs",
        folder: "src",
        state: 'M',
        added: 2,
        removed: 0,
        before: "mod cart;\nmod item;\nmod money;\n\npub use cart::Cart;\npub use item::Item;\npub use money::Money;\n",
        after: "mod cart;\nmod coupon;\nmod item;\nmod money;\n\npub use cart::Cart;\npub use coupon::Coupon;\npub use item::Item;\npub use money::Money;\n",
    },
    File {
        name: "Cargo.toml",
        folder: "",
        state: 'M',
        added: 1,
        removed: 1,
        before: "[package]\nname = \"shop\"\nversion = \"1.4.0\"\nedition = \"2024\"\n",
        after: "[package]\nname = \"shop\"\nversion = \"1.5.0\"\nedition = \"2024\"\n",
    },
    File {
        name: "discount.rs",
        folder: "src/old",
        state: 'D',
        added: 0,
        removed: 3,
        before: "pub fn discount(price: f64) -> f64 {\n    price * 0.9\n}\n",
        after: "",
    },
];

/// Title, author and time.
const COMMITS: [(&str, &str, &str); 6] = [
    ("Show the total in the header", "Ana Souza", "2 hours ago"),
    ("Keep the cart after a restart", "Leo Martins", "Yesterday"),
    ("Round prices to the cent", "Ana Souza", "Yesterday"),
    ("Add tests for an empty cart", "Bruno Lima", "Monday"),
    ("Move money to its own file", "Ana Souza", "Monday"),
    ("First version", "Leo Martins", "Dec 21"),
];

/// Changed files on the left, what changed in each one on the right and a commit below.
pub struct SourceControl {
    tab: usize,
    file: usize,
    staged: [bool; FILES.len()],
    message: Entity<Textarea>,
}

impl SourceControl {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| {
            Textarea::new("Commit message", cx)
                .placeholder("What changed?")
                .default_value("Accept coupons in the cart")
                .min_rows(2)
                .max_rows(4)
        });
        cx.subscribe(&message, |_, _, event, cx| {
            if matches!(event, InputChange::Change(_)) {
                cx.notify();
            }
        })
        .detach();
        Self {
            tab: 0,
            file: 0,
            staged: [true, true, true, false, false],
            message,
        }
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        self.staged = [false; FILES.len()];
        self.message
            .update(cx, |message, cx| message.set_value("", cx));
        cx.notify();
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        div()
            .p(space::SM)
            .border_b_1()
            .border_color(cx.theme().colors.border)
            .child(
                Toolbar::new("repository", "Repository")
                    .item(
                        ToolbarItem::new("project", "shop")
                            .icon(IconName::FolderGit2)
                            .show_label(),
                    )
                    .item(
                        ToolbarItem::new("branch", "feature/coupons")
                            .icon(IconName::GitBranch)
                            .show_label(),
                    )
                    .end()
                    .item(ToolbarItem::new("fetch", "Fetch").icon(IconName::RefreshCw))
                    .item(ToolbarItem::new("pull", "Pull").icon(IconName::ArrowDown))
                    .separator()
                    .content(
                        Button::new("push", "Push 2")
                            .icon(IconName::ArrowUp)
                            .variant(ButtonVariant::Outline)
                            .size(ControlSize::Sm),
                    ),
            )
    }

    /// A file with its box to stage it. A click on the rest of the row shows the changes.
    fn file(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let file = &FILES[index];
        let theme = cx.theme();
        let colors = &theme.colors;
        let color = match file.state {
            'A' => colors.success,
            'D' => colors.destructive,
            _ => colors.warning,
        };
        let selected = self.file == index;
        div()
            .id(file.name)
            .flex()
            .items_center()
            .gap(space::SM)
            .h(px(36.))
            .px(space::SM)
            .rounded(theme.radius_sm())
            .when(selected, |this| this.bg(colors.muted))
            .hover(|this| this.bg(colors.muted))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.file = index;
                cx.notify();
            }))
            .child(
                Checkbox::new(("stage", index), format!("Stage {}", file.name))
                    .hide_label(true)
                    .checked(self.staged[index])
                    .on_change(cx.listener(move |this, on: &bool, _, cx| {
                        this.staged[index] = *on;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.))
                    .child(div().flex_none().child(file.name))
                    .child(
                        div()
                            .truncate()
                            .text_color(colors.muted_foreground)
                            .child(file.folder),
                    ),
            )
            .child(
                div()
                    .font_family(theme.mono_font_family.clone())
                    .text_xs()
                    .text_color(color)
                    .child(file.state.to_string()),
            )
    }

    fn changes(&self, cx: &mut Context<Self>) -> AnyElement {
        let staged = self.staged.iter().filter(|staged| **staged).count();
        let ready = staged > 0 && !self.message.read(cx).value().trim().is_empty();
        let border = cx.theme().colors.border;
        let action = match staged {
            0 => "Commit".to_string(),
            1 => "Commit 1 file".to_string(),
            _ => format!("Commit {staged} files"),
        };
        let files: Vec<_> = (0..FILES.len())
            .map(|index| self.file(index, cx).into_any_element())
            .collect();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                ScrollArea::new("files", "Changed files")
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .p(space::SM)
                            .children(files),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::SM)
                    .p(space::MD)
                    .border_t_1()
                    .border_color(border)
                    .child(self.message.clone())
                    .child(
                        Button::new("commit", action)
                            .icon(IconName::Check)
                            .w_full()
                            .disabled(!ready)
                            .on_click(cx.listener(|this, _, _, cx| this.commit(cx))),
                    ),
            )
            .into_any_element()
    }

    /// The last commits, joined by a line as in the graph of a Git client.
    fn history(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = &cx.theme().colors;
        let commits = COMMITS
            .into_iter()
            .enumerate()
            .map(|(index, (title, author, time))| {
                let pushed = index > 1;
                let color = if pushed {
                    colors.charts[0]
                } else {
                    colors.charts[1]
                };
                let line = |visible: bool| {
                    div()
                        .w(px(2.))
                        .flex_1()
                        .when(visible, |this| this.bg(color.opacity(0.4)))
                };
                div()
                    .flex()
                    .gap(space::MD)
                    .h(px(54.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .w(px(12.))
                            .child(line(index > 0))
                            .child(
                                div()
                                    .size(px(10.))
                                    .rounded_full()
                                    .border_2()
                                    .border_color(color),
                            )
                            .child(line(index + 1 < COMMITS.len())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .py(space::SM)
                            .line_height(px(19.))
                            .child(div().truncate().child(title))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child(format!("{author}, {time}")),
                            ),
                    )
            });
        ScrollArea::new("history", "History")
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px(space::LG)
                    .py(space::XS)
                    .children(commits),
            )
            .into_any_element()
    }
}

impl Render for SourceControl {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let file = &FILES[self.file];
        let list = if self.tab == 0 {
            self.changes(cx)
        } else {
            self.history(cx)
        };
        let toolbar = self.toolbar(cx);
        let border = cx.theme().colors.border;
        let muted = cx.theme().colors.muted_foreground;
        let path = if file.folder.is_empty() {
            file.name.to_string()
        } else {
            format!("{}/{}", file.folder, file.name)
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(toolbar)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w(px(300.))
                            .border_r_1()
                            .border_color(border)
                            .child(
                                div().p(space::MD).pb(space::XS).child(
                                    Tabs::new("view", "View")
                                        .tabs(["Changes", "History"])
                                        .selected(self.tab)
                                        .on_change(cx.listener(|this, tab: &usize, _, cx| {
                                            this.tab = *tab;
                                            cx.notify();
                                        })),
                                ),
                            )
                            .child(list),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(space::SM)
                                    .h(px(52.))
                                    .px(space::LG)
                                    .child(Icon::new(IconName::FileCode).color(muted))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(path.clone()),
                                    )
                                    .child(
                                        Badge::new(format!("+{}", file.added))
                                            .variant(BadgeVariant::Success),
                                    )
                                    .child(
                                        Badge::new(format!("-{}", file.removed))
                                            .variant(BadgeVariant::Destructive),
                                    ),
                            )
                            .child(
                                ScrollArea::new("changes", "Changes in the file")
                                    .flex_1()
                                    .min_h_0()
                                    .child(div().px(space::LG).pb(space::LG).child(Diff::new(
                                        file.name,
                                        file.before,
                                        file.after,
                                    ))),
                            ),
                    ),
            )
            .child(
                StatusBar::new("status", "Repository status")
                    .item(StatusBarItem::new("branch", "feature/coupons").icon(IconName::GitBranch))
                    .item(StatusBarItem::new("sync", "2 to push").icon(IconName::ArrowUp))
                    .end()
                    .item(StatusBarItem::new("checks", "Tests passed").icon(IconName::CircleCheck))
                    .item(StatusBarItem::new("language", "Rust")),
            )
    }
}