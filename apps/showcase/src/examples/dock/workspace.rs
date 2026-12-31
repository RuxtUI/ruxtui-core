use gpui::{Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use ruxtui::{
    ActiveTheme, Button, ButtonVariant, CodeBlock, Dock, DockLayout, DockPanel, IconName,
    tokens::{ControlSize, space},
};

const CODE: &str = "fn main() {\n    println!(\"Hello\");\n}";

fn start() -> DockLayout {
    DockLayout::row([
        (32., DockLayout::tabs(["files", "search"])),
        (
            68.,
            DockLayout::column([
                (62., DockLayout::tabs(["editor", "preview"])),
                (38., DockLayout::tabs(["terminal"])),
            ]),
        ),
    ])
}

pub struct Example {
    layout: DockLayout,
}

impl Default for Example {
    fn default() -> Self {
        Self { layout: start() }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let note = |text: &'static str| {
            div()
                .p(space::SM)
                .text_color(colors.muted_foreground)
                .child(SharedString::from(text))
        };
        div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .w_full()
            .child(
                Dock::new("workspace", "Workspace", self.layout.clone())
                    .panels([
                        DockPanel::new("files", "Files")
                            .icon(IconName::Folder)
                            .child(note("main.rs")),
                        DockPanel::new("search", "Search")
                            .icon(IconName::Search)
                            .closable(true)
                            .child(note("Nothing found")),
                        DockPanel::new("editor", "main.rs")
                            .icon(IconName::FileCode)
                            .child(CodeBlock::new("code", CODE).line_numbers(1)),
                        DockPanel::new("preview", "Preview")
                            .closable(true)
                            .child(note("Run the project to see it here.")),
                        DockPanel::new("terminal", "Terminal")
                            .closable(true)
                            .child(note("Finished in 2.4s")),
                    ])
                    .on_change(cx.listener(|this, layout: &DockLayout, _, cx| {
                        this.layout = layout.clone();
                        cx.notify();
                    }))
                    .h(px(400.))
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(colors.border),
            )
            .child(
                div().flex().child(
                    Button::new("reset", "Reset the layout")
                        .variant(ButtonVariant::Outline)
                        .size(ControlSize::Sm)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.layout = start();
                            cx.notify();
                        })),
                ),
            )
    }
}
