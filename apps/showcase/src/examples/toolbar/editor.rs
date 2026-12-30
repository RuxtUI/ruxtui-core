use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, IconName, Input, InputGroup, Toolbar, ToolbarItem, tokens::ControlSize};

const STYLES: [(&str, IconName, &str); 3] = [
    ("Bold", IconName::LetterB, "secondary-b"),
    ("Italic", IconName::Italic, "secondary-i"),
    ("Underline", IconName::Underline, "secondary-u"),
];

const ALIGNMENTS: [(&str, IconName); 3] = [
    ("Align left", IconName::TextAlignStart),
    ("Align center", IconName::TextAlignCenter),
    ("Align right", IconName::TextAlignEnd),
];

pub struct Example {
    styles: [bool; STYLES.len()],
    alignment: usize,
    search: Entity<Input>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            styles: [false; STYLES.len()],
            alignment: 0,
            search: cx.new(|cx| {
                Input::new("Find", cx)
                    .placeholder("Find")
                    .size(ControlSize::Sm)
            }),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let styles = STYLES
            .into_iter()
            .enumerate()
            .map(|(index, (name, icon, keys))| {
                ToolbarItem::toggle(name, name, self.styles[index])
                    .icon(icon)
                    .shortcut(keys)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.styles[index] = !this.styles[index];
                        cx.notify();
                    }))
            });
        let alignments = ALIGNMENTS
            .into_iter()
            .enumerate()
            .map(|(index, (name, icon))| {
                ToolbarItem::toggle(name, name, self.alignment == index)
                    .icon(icon)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.alignment = index;
                        cx.notify();
                    }))
            });
        Toolbar::new("editor", "Text editor")
            .p_1()
            .border_1()
            .border_color(cx.theme().colors.border)
            .rounded(cx.theme().radius)
            .group("Text style", styles)
            .separator()
            .group("Alignment", alignments)
            .end()
            .content(
                div()
                    .w(px(140.))
                    .child(InputGroup::new(self.search.clone()).leading(IconName::Search)),
            )
            .item(ToolbarItem::new("share", "Share"))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn changes_the_style_and_the_alignment(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        activate(cx, 1);
        cx.simulate_keystrokes("right right right right");
        activate(cx, 0);
        example.read_with(cx, |example, _| {
            assert_eq!(example.styles, [true, false, false]);
            assert_eq!(example.alignment, 1);
        });
    }
}
