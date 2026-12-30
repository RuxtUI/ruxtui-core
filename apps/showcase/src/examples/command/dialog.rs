use gpui::{App, Context, IntoElement, KeyBinding, Render, Window, actions, div, prelude::*};
use ruxtui::{Button, ButtonVariant, CommandDialog, CommandItem, CommandPalette, IconName, Kbd};

actions!(command_example, [TogglePalette]);

pub struct Example {
    open: bool,
    last: Option<&'static str>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.bind_keys(["ctrl-k", "cmd-k"].map(|keys| KeyBinding::new(keys, TogglePalette, None)));
        let example = cx.weak_entity();
        // On the application, so that it works wherever the focus is.
        App::on_action(cx, move |_: &TogglePalette, cx| {
            example
                .update(cx, |this, cx| this.set_open(!this.open, cx))
                .ok();
        });
        Self {
            open: false,
            last: None,
        }
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = cx.weak_entity();
        let action = |name: &'static str, icon| {
            CommandItem::new(name)
                .icon(icon)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.last = Some(name);
                    cx.notify();
                }))
        };
        let palette = CommandPalette::new("palette", "Commands")
            .placeholder("Type a command or search...")
            .group("Files")
            .item(action("New file", IconName::FilePlus).shortcut("secondary-n"))
            .item(action("Open folder", IconName::Folder).keywords(["directory"]))
            .separator()
            .group("View")
            .item(action("Toggle sidebar", IconName::PanelLeft))
            .item(action("Change theme", IconName::Moon).keywords(["dark", "light"]));

        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                Button::new("open", "Search commands")
                    .icon(IconName::Search)
                    .variant(ButtonVariant::Outline)
                    .on_click(cx.listener(|this, _, _, cx| this.set_open(true, cx))),
            )
            .child(Kbd::shortcut("secondary-k"))
            .children(self.last.map(|name| format!("Last action: {name}")))
            .child(
                CommandDialog::new(palette)
                    .open(self.open)
                    .on_close(move |_, cx| {
                        close.update(cx, |this, cx| this.set_open(false, cx)).ok();
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_shortcut_opens_and_closes_it(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        let state = |cx: &mut gpui::VisualTestContext| {
            example.read_with(cx, |example, _| (example.open, example.last))
        };
        cx.simulate_keystrokes("ctrl-k");
        assert_eq!(state(cx), (true, None));
        cx.simulate_keystrokes("ctrl-k");
        assert_eq!(state(cx), (false, None));
        cx.simulate_keystrokes("ctrl-k");
        cx.simulate_input("dark");
        cx.simulate_keystrokes("enter");
        assert_eq!(state(cx), (false, Some("Change theme")));
    }
}
