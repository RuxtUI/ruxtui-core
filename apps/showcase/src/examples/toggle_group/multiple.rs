use gpui::{Context, IntoElement, Render, Window};
use ruxtui::{IconName, Toggle, ToggleGroup, ToggleVariant};

const STYLES: [(&str, IconName); 3] = [
    ("Bold", IconName::LetterB),
    ("Italic", IconName::Italic),
    ("Underline", IconName::Underline),
];

#[derive(Default)]
pub struct Example {
    styles: [bool; STYLES.len()],
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ToggleGroup::new("style", "Text style")
            .variant(ToggleVariant::Outline)
            .items(STYLES.into_iter().enumerate().map(|(index, (name, icon))| {
                Toggle::icon_only(name, name, icon)
                    .pressed(self.styles[index])
                    .on_change(cx.listener(move |this, pressed: &bool, _, cx| {
                        this.styles[index] = *pressed;
                        cx.notify();
                    }))
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn presses_many(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        activate(cx, 1);
        cx.simulate_keystrokes("end");
        activate(cx, 0);
        let styles = example.read_with(cx, |example, _| example.styles);
        assert_eq!(styles, [true, false, true]);
    }
}
