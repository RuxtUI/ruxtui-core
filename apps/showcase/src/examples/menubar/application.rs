use gpui::{
    App, Context, Entity, IntoElement, KeyBinding, Menu, MenuItem, OsAction, Render, Window,
    actions, div, prelude::*, px,
};
use ruxtui::{
    AppMenubar, Input,
    actions::{Copy, Cut, Paste, Redo, SelectAll, Undo},
};

actions!(notes, [NewNote, ToggleWrap]);

pub struct Example {
    title: Entity<Input>,
    notes: usize,
    wrap: bool,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.bind_keys([KeyBinding::new("alt-z", ToggleWrap, None)]);
        // For the whole application, so that the items work wherever the focus is.
        let (new_note, toggle_wrap) = (cx.weak_entity(), cx.weak_entity());
        App::on_action(cx, move |_: &NewNote, cx| {
            let _ = new_note.update(cx, |this, cx| {
                this.notes += 1;
                cx.notify();
            });
        });
        App::on_action(cx, move |_: &ToggleWrap, cx| {
            let _ = toggle_wrap.update(cx, |this, cx| {
                this.wrap = !this.wrap;
                set_menus(this.wrap, cx);
                cx.notify();
            });
        });
        set_menus(true, cx);
        Self {
            title: cx.new(|cx| Input::new("Title", cx).default_value("Shopping list")),
            notes: 1,
            wrap: true,
        }
    }
}

fn set_menus(wrap: bool, cx: &mut App) {
    let edit = [
        MenuItem::os_action("Undo", Undo, OsAction::Undo),
        MenuItem::os_action("Redo", Redo, OsAction::Redo),
        MenuItem::separator(),
        MenuItem::os_action("Cut", Cut, OsAction::Cut),
        MenuItem::os_action("Copy", Copy, OsAction::Copy),
        MenuItem::os_action("Paste", Paste, OsAction::Paste),
        MenuItem::os_action("Select all", SelectAll, OsAction::SelectAll),
    ];
    AppMenubar::set_menus(
        [
            Menu::new("Notes").items([MenuItem::action("New note", NewNote)]),
            Menu::new("Edit").items(edit),
            Menu::new("View").items([MenuItem::action("Wrap lines", ToggleWrap).checked(wrap)]),
        ],
        cx,
    );
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_4()
            .child(AppMenubar::new("menus", "Application"))
            .child(div().w(px(240.)).child(self.title.clone()))
            .child(format!(
                "Notes: {}. Wrap lines: {}.",
                self.notes,
                if self.wrap { "on" } else { "off" }
            ))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn the_actions_of_the_menus_work(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, Example::new);
        cx.dispatch_action(NewNote);
        cx.simulate_keystrokes("alt-z");
        example.read_with(cx, |example, _| {
            assert_eq!(example.notes, 2);
            assert!(!example.wrap);
        });
    }
}
