use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::{ActiveTheme, IconName, Toolbar, ToolbarItem};

const ACTIONS: [(&str, IconName); 5] = [
    ("Reply", IconName::Reply),
    ("Forward", IconName::Forward),
    ("Archive", IconName::Archive),
    ("Move", IconName::FolderInput),
    ("Print", IconName::Printer),
];

#[derive(Default)]
pub struct Example {
    last: Option<&'static str>,
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .max_w(px(300.))
            .child(
                ACTIONS.into_iter().fold(
                    Toolbar::new("message", "Message")
                        .p_1()
                        .border_1()
                        .border_color(cx.theme().colors.border)
                        .rounded(cx.theme().radius),
                    |toolbar, (name, icon)| {
                        toolbar.item(
                            ToolbarItem::new(name, name)
                                .icon(icon)
                                .show_label()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.last = Some(name);
                                    cx.notify();
                                })),
                        )
                    },
                ),
            )
            .child(match self.last {
                Some(name) => format!("Last action: {name}"),
                None => "Choose an action".into(),
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn runs_an_action_of_the_menu(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab end");
        activate(cx, 0);
        cx.simulate_keystrokes("end enter");
        let last = example.read_with(cx, |example, _| example.last);
        assert_eq!(last, Some("Print"));
    }
}
