use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, IconName, Toolbar, ToolbarItem};

const TOOLS: [(&str, IconName, &str); 4] = [
    ("Select", IconName::MousePointer2, "v"),
    ("Hand", IconName::Hand, "h"),
    ("Rectangle", IconName::Square, "r"),
    ("Pencil", IconName::Pencil, "p"),
];

#[derive(Default)]
pub struct Example {
    tool: usize,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tools = TOOLS
            .into_iter()
            .enumerate()
            .map(|(index, (name, icon, key))| {
                ToolbarItem::toggle(name, name, self.tool == index)
                    .icon(icon)
                    .shortcut(key)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tool = index;
                        cx.notify();
                    }))
            });
        div().flex().h(px(240.)).child(
            Toolbar::new("tools", "Tools")
                .vertical()
                .p_1()
                .border_1()
                .border_color(cx.theme().colors.border)
                .rounded(cx.theme().radius)
                .group("Tools", tools)
                .separator()
                .item(ToolbarItem::new("zoom", "Zoom in").icon(IconName::ZoomIn))
                .end()
                .item(ToolbarItem::new("settings", "Settings").icon(IconName::Settings)),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn picks_a_tool_with_the_keyboard(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab down down");
        activate(cx, 0);
        assert_eq!(example.read_with(cx, |example, _| example.tool), 2);
    }
}
