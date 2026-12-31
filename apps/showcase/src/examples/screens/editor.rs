use std::{ops::Range, time::Duration};

use gpui::{
    App, Context, Entity, HighlightStyle, IntoElement, KeyBinding, Render, SharedString, Task,
    UnderlineStyle, Window, actions, div, prelude::*, px,
};
use ruxtui::{
    ActiveTheme, Button, ButtonVariant, CodeEditor, CommandDialog, CommandItem, CommandPalette,
    Dock, DockLayout, DockPanel, DockSide, EmptyState, IconName, InputChange, Item, Kbd, MenuEntry,
    MenuList, Menubar, ScrollArea, StatusBar, StatusBarItem, Tree, TreeNode,
    tokens::{ControlSize, TextToken as _, space, text},
};

actions!(editor_screen, [TogglePalette]);

const MAIN: &str = r#"mod cart;
mod money;

use cart::{Cart, Item};

fn main() {
    let mut cart = Cart::default();
    cart.add(Item::new("Keyboard", 8990));
    cart.add(Item::new("Mouse", 3900));

    println!("{} items", cart.len());
    println!("Total: {}", money::format(cart.total()));
}
"#;

const CART: &str = r#"/// Something that a store sells. The price is in cents.
#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    pub price: u64,
}

impl Item {
    pub fn new(name: &str, price: u64) -> Self {
        Self { name: name.into(), price }
    }
}

#[derive(Default)]
pub struct Cart {
    items: Vec<Item>,
}

impl Cart {
    pub fn add(&mut self, item: Item) {
        // TODO: join items with the same name
        self.items.push(item);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Price of everything, with the shipping.
    pub fn total(&self) -> u64 {
        let sum: u64 = self.items.iter().map(|item| item.price).sum();
        if sum < 10000 { sum + 1200 } else { sum }
    }
}
"#;

const MONEY: &str = r#"/// Writes cents as a price, such as `$128.90`.
pub fn format(cents: u64) -> String {
    // TODO: other currencies
    format!("${}.{:02}", cents / 100, cents % 100)
}
"#;

const CARGO: &str = r#"[package]
name = "store"
version = "0.1.0"
edition = "2024"
"#;

const FILES: [(&str, &str); 4] = [
    ("main.rs", MAIN),
    ("cart.rs", CART),
    ("money.rs", MONEY),
    ("Cargo.toml", CARGO),
];

const OUTPUT: [&str; 5] = [
    "$ cargo run",
    "   Compiling store v0.1.0",
    "    Finished `dev` profile in 0.84s",
    "2 items",
    "Total: $128.90",
];

const KEYWORDS: [&str; 14] = [
    "derive", "else", "fn", "for", "if", "impl", "let", "mod", "mut", "pub", "self", "Self",
    "struct", "use",
];

/// Colors words, comments and strings. An application would use a highlighter that knows
/// the language.
fn highlight(code: &str, cx: &App) -> Vec<(Range<usize>, HighlightStyle)> {
    let colors = &cx.theme().colors;
    let mut parts = Vec::new();
    let mut at = 0;
    while let Some(first) = code[at..].chars().next() {
        let rest = &code[at..];
        let (length, color) = if rest.starts_with("//") {
            let end = rest.find('\n').unwrap_or(rest.len());
            (end, Some(colors.muted_foreground))
        } else if first == '"' {
            let end = rest[1..].find('"').map_or(rest.len(), |end| end + 2);
            (end, Some(colors.success))
        } else if first.is_alphanumeric() {
            let end = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let color = if KEYWORDS.contains(&&rest[..end]) {
                Some(colors.info)
            } else {
                first.is_numeric().then_some(colors.warning)
            };
            (end, color)
        } else {
            (first.len_utf8(), None)
        };
        if let Some(color) = color {
            parts.push((at..at + length, HighlightStyle::color(color)));
        }
        at += length;
    }
    parts
}

struct Problem {
    file: usize,
    line: usize,
    range: Range<usize>,
    text: SharedString,
}

/// A code editor: panels that move, files, problems, a terminal and a command palette.
pub struct Editor {
    layout: DockLayout,
    editors: Vec<Entity<CodeEditor>>,
    active: usize,
    problems: Vec<Problem>,
    output: Vec<&'static str>,
    running: Option<Task<()>>,
    palette: bool,
}

fn start() -> DockLayout {
    DockLayout::row([
        (22., DockLayout::tabs(["files"])),
        (
            78.,
            DockLayout::column([
                (68., DockLayout::tabs(["cart.rs", "main.rs"])),
                (32., DockLayout::tabs(["terminal", "problems"])),
            ]),
        ),
    ])
}

/// Panels of each group, with the one on screen.
fn groups(layout: &DockLayout) -> Vec<(&[SharedString], usize)> {
    match layout {
        DockLayout::Tabs { panels, selected } => vec![(panels, *selected)],
        DockLayout::Split { parts, .. } => {
            parts.iter().flat_map(|(_, part)| groups(part)).collect()
        }
    }
}

fn file(id: &str) -> Option<usize> {
    FILES.iter().position(|(name, _)| *name == id)
}

impl Editor {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.bind_keys(["ctrl-k", "cmd-k"].map(|keys| KeyBinding::new(keys, TogglePalette, None)));
        let this = cx.weak_entity();
        // On the application, so that it works wherever the focus is.
        App::on_action(cx, move |_: &TogglePalette, cx| {
            this.update(cx, |this, cx| this.set_palette(!this.palette, cx))
                .ok();
        });
        let editors = FILES
            .into_iter()
            .map(|(name, code)| {
                let editor = cx.new(|cx| {
                    CodeEditor::new(name, cx)
                        .default_value(code)
                        .line_comment(if name.ends_with(".rs") { "//" } else { "#" })
                        .highlighter(highlight)
                });
                cx.observe(&editor, |_, _, cx| cx.notify()).detach();
                cx.subscribe(&editor, |this, _, event, cx| {
                    if let InputChange::Change(_) = event {
                        this.find_problems(cx);
                    }
                })
                .detach();
                editor
            })
            .collect();
        let mut this = Self {
            layout: start(),
            editors,
            active: 1,
            problems: Vec::new(),
            output: OUTPUT.to_vec(),
            running: None,
            palette: false,
        };
        this.find_problems(cx);
        this
    }

    fn set_palette(&mut self, open: bool, cx: &mut Context<Self>) {
        self.palette = open;
        cx.notify();
    }

    /// Underlines what is still to do. An application would ask the compiler.
    fn find_problems(&mut self, cx: &mut Context<Self>) {
        let underline = HighlightStyle {
            underline: Some(UnderlineStyle {
                color: Some(cx.theme().colors.warning),
                thickness: px(1.),
                wavy: true,
            }),
            ..HighlightStyle::default()
        };
        self.problems.clear();
        for (file, editor) in self.editors.iter().enumerate() {
            let code = editor.read(cx).value().clone();
            let mut marks = Vec::new();
            for (start, _) in code.match_indices("TODO") {
                let end = code[start..]
                    .find('\n')
                    .map_or(code.len(), |end| start + end);
                marks.push((start..end, underline));
                self.problems.push(Problem {
                    file,
                    line: code[..start].matches('\n').count() + 1,
                    range: start..end,
                    text: code[start..end]
                        .trim_start_matches("TODO: ")
                        .to_owned()
                        .into(),
                });
            }
            editor.update(cx, |editor, cx| editor.set_marks(marks, cx));
        }
        cx.notify();
    }

    /// Shows a file with the other ones, wherever the user moved them.
    fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        let (name, _) = FILES[index];
        if !self.layout.contains(name) {
            let with_code = groups(&self.layout)
                .iter()
                .position(|(panels, _)| panels.iter().any(|panel| file(panel).is_some()));
            self.layout.open(name);
            match with_code {
                Some(group) => self.layout.move_panel(name, group, DockSide::Center),
                None => self.layout.move_panel(name, 0, DockSide::Right),
            }
        }
        self.layout.open(name);
        self.active = index;
        cx.notify();
    }

    fn show(&mut self, panel: &'static str, cx: &mut Context<Self>) {
        self.layout.open(panel);
        cx.notify();
    }

    fn change_layout(&mut self, layout: &DockLayout, cx: &mut Context<Self>) {
        self.layout = layout.clone();
        let on_screen: Vec<_> = groups(layout)
            .iter()
            .filter_map(|(panels, selected)| file(panels.get(*selected)?))
            .collect();
        if !on_screen.contains(&self.active) {
            self.active = on_screen.first().copied().unwrap_or(self.active);
        }
        cx.notify();
    }

    fn run(&mut self, cx: &mut Context<Self>) {
        self.output.clear();
        self.show("terminal", cx);
        self.running = Some(cx.spawn(async move |this, cx| {
            for line in OUTPUT {
                cx.background_executor()
                    .timer(Duration::from_millis(280))
                    .await;
                let shown = this.update(cx, |this, cx| {
                    this.output.push(line);
                    cx.notify();
                });
                if shown.is_err() {
                    return;
                }
            }
            this.update(cx, |this, cx| {
                this.running = None;
                cx.notify();
            })
            .ok();
        }));
    }

    fn menus(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let open = |index: usize| {
            MenuEntry::new(FILES[index].0)
                .icon(IconName::FileCode)
                .on_click(cx.listener(move |this, _, _, cx| this.open(index, cx)))
        };
        let show = |label: &'static str, panel: &'static str| {
            MenuEntry::checkbox(label, self.layout.contains(panel)).on_click(cx.listener(
                move |this, _, _, cx| {
                    if this.layout.contains(panel) {
                        this.layout.close(panel);
                    } else {
                        this.layout.open(panel);
                    }
                    cx.notify();
                },
            ))
        };
        let reset = MenuEntry::new("Reset the layout").on_click(cx.listener(|this, _, _, cx| {
            this.layout = start();
            cx.notify();
        }));
        let run = MenuEntry::new("Run")
            .icon(IconName::Play)
            .on_click(cx.listener(|this, _, _, cx| this.run(cx)));
        Menubar::new("menus", "Editor")
            .menu("File", MenuList::new().items((0..FILES.len()).map(open)))
            .menu(
                "View",
                MenuList::new()
                    .item(show("Files", "files"))
                    .item(show("Terminal", "terminal"))
                    .item(show("Problems", "problems"))
                    .separator()
                    .item(reset),
            )
            .menu("Run", MenuList::new().item(run))
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(space::SM)
            .h(px(44.))
            .px(space::SM)
            .border_b_1()
            .border_color(cx.theme().colors.border)
            .child(self.menus(cx))
            .child(div().flex_1())
            .child(
                Button::new("search", "Search commands")
                    .icon(IconName::Search)
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Sm)
                    .on_click(cx.listener(|this, _, _, cx| this.set_palette(true, cx))),
            )
            .child(Kbd::shortcut("secondary-k"))
            .child(div().flex_1())
            .child(
                Button::new("run", "Run")
                    .icon(IconName::Play)
                    .size(ControlSize::Sm)
                    .loading(self.running.is_some())
                    .on_click(cx.listener(|this, _, _, cx| this.run(cx))),
            )
    }

    fn tree(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let code = |name: &'static str| TreeNode::new(name, name).icon(IconName::FileCode);
        let folder = |id: &'static str, children: Vec<TreeNode>| {
            TreeNode::new(id, id)
                .icon(IconName::Folder)
                .open_icon(IconName::FolderOpen)
                .children(children)
        };
        let source = ["cart.rs", "main.rs", "money.rs"].map(code).to_vec();
        let open = cx.listener(|this, id: &SharedString, _, cx| {
            if let Some(index) = file(id) {
                this.open(index, cx);
            }
        });
        div().size_full().p(space::XS).child(
            Tree::new("files", "Files of the project")
                .nodes(vec![folder(
                    "store",
                    vec![folder("src", source), code("Cargo.toml")],
                )])
                .open(["store", "src"])
                .selected(Some(FILES[self.active].0.into()))
                .on_change(open)
                .size_full(),
        )
    }

    fn terminal(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        ScrollArea::new("terminal", "Terminal").size_full().child(
            div()
                .p(space::MD)
                .font_family(theme.mono_font_family.clone())
                .text_token(text::SM)
                .text_color(theme.colors.muted_foreground)
                .children(self.output.iter().map(|line| div().child(*line))),
        )
    }

    fn problem_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.problems.is_empty() {
            return EmptyState::new("No problems")
                .icon(IconName::CircleCheck)
                .into_any_element();
        }
        let rows = self.problems.iter().enumerate().map(|(index, problem)| {
            let (file, range) = (problem.file, problem.range.clone());
            let place = format!("{}, line {}", FILES[file].0, problem.line);
            Item::new(("problem", index), problem.text.clone())
                .description(place)
                .icon(IconName::TriangleExclamationPoint)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open(file, cx);
                    this.editors[file].update(cx, |editor, cx| editor.select(range.clone(), cx));
                }))
        });
        ScrollArea::new("problems", "Problems")
            .size_full()
            .child(div().p(space::XS).children(rows))
            .into_any_element()
    }

    fn status(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (line, column) = self.editors[self.active].read(cx).caret();
        StatusBar::new("status", "Status")
            .item(StatusBarItem::new("branch", "main").icon(IconName::GitBranch))
            .item(
                StatusBarItem::new("todo", format!("{} to do", self.problems.len()))
                    .icon(IconName::TriangleExclamationPoint)
                    .on_click(cx.listener(|this, _, _, cx| this.show("problems", cx))),
            )
            .end()
            .item(StatusBarItem::new(
                "caret",
                format!("Line {line}, column {column}"),
            ))
            .item(StatusBarItem::new("language", FILES[self.active].0))
    }

    fn commands(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let files = (0..FILES.len()).map(|index| {
            CommandItem::new(FILES[index].0)
                .icon(IconName::FileCode)
                .on_click(cx.listener(move |this, _, _, cx| this.open(index, cx)))
        });
        let palette = CommandPalette::new("palette", "Commands")
            .placeholder("Type a command or search...")
            .group("Files")
            .items(files)
            .separator()
            .group("Project")
            .item(
                CommandItem::new("Run")
                    .icon(IconName::Play)
                    .on_click(cx.listener(|this, _, _, cx| this.run(cx))),
            )
            .item(
                CommandItem::new("Show problems")
                    .icon(IconName::TriangleExclamationPoint)
                    .on_click(cx.listener(|this, _, _, cx| this.show("problems", cx))),
            );
        let this = cx.weak_entity();
        CommandDialog::new(palette)
            .open(self.palette)
            .on_close(move |_, cx| {
                this.update(cx, |this, cx| this.set_palette(false, cx)).ok();
            })
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let code = FILES.iter().zip(&self.editors).map(|((name, _), editor)| {
            DockPanel::new(*name, *name)
                .icon(IconName::FileCode)
                .closable(true)
                .child(editor.clone())
        });
        let dock = Dock::new("workspace", "Workspace", self.layout.clone())
            .panels(code)
            .panels([
                DockPanel::new("files", "Files")
                    .icon(IconName::Folder)
                    .child(self.tree(cx)),
                DockPanel::new("terminal", "Terminal")
                    .icon(IconName::Terminal)
                    .child(self.terminal(cx)),
                DockPanel::new("problems", "Problems")
                    .icon(IconName::TriangleExclamationPoint)
                    .child(self.problem_list(cx)),
            ])
            .on_change(cx.listener(|this, layout, _, cx| this.change_layout(layout, cx)))
            .flex_1()
            .min_h_0();
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(self.header(cx))
            .child(dock)
            .child(self.status(cx))
            .child(self.commands(cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn files_open_next_to_the_other_ones(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, Editor::new);
        editor.update(cx, |editor, cx| editor.open(2, cx));
        editor.read_with(cx, |editor, _| {
            let groups = groups(&editor.layout);
            assert_eq!(groups[1].0, ["cart.rs", "main.rs", "money.rs"]);
            assert_eq!(groups[1].1, 2);
        });
        editor.update(cx, |editor, cx| {
            for (name, _) in FILES {
                editor.layout.close(name);
            }
            editor.open(0, cx);
        });
        editor.read_with(cx, |editor, _| {
            assert_eq!(groups(&editor.layout)[1].0, ["main.rs"]);
        });
    }

    #[gpui::test]
    fn follows_what_is_to_do(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, Editor::new);
        editor.read_with(cx, |editor, _| assert_eq!(editor.problems.len(), 2));
        editor.update(cx, |editor, cx| {
            editor.editors[2].update(cx, |money, cx| money.set_value("", cx));
            editor.find_problems(cx);
        });
        editor.read_with(cx, |editor, _| assert_eq!(editor.problems.len(), 1));
    }

    #[gpui::test]
    fn runs_the_project_line_by_line(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, Editor::new);
        editor.update(cx, |editor, cx| editor.run(cx));
        editor.read_with(cx, |editor, _| assert!(editor.output.is_empty()));
        for _ in OUTPUT {
            cx.executor().advance_clock(Duration::from_millis(280));
            cx.run_until_parked();
        }
        editor.read_with(cx, |editor, _| {
            assert_eq!(editor.output, OUTPUT);
            assert!(editor.running.is_none());
        });
    }

    #[gpui::test]
    fn the_shortcut_opens_the_commands(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, Editor::new);
        cx.simulate_keystrokes("ctrl-k");
        cx.simulate_input("money");
        cx.simulate_keystrokes("enter");
        editor.read_with(cx, |editor, _| assert_eq!(editor.active, 2));
    }
}
