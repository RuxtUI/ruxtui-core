use gpui::{
    Context, Entity, HighlightStyle, IntoElement, Render, UnderlineStyle, Window, div, prelude::*,
    px,
};
use ruxtui::{ActiveTheme, CodeEditor, InputChange, tokens::space};

const SETTINGS: &str = "host = localhost\nport 8080\nworkers = 4\n";

pub struct Example {
    editor: Entity<CodeEditor>,
    problem: Option<usize>,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| CodeEditor::new("Settings", cx).default_value(SETTINGS));
        cx.subscribe(&editor, |this, _, event, cx| {
            if let InputChange::Change(_) = event {
                this.look(cx);
            }
        })
        .detach();
        let mut this = Self {
            editor,
            problem: None,
        };
        this.look(cx);
        this
    }

    /// Underlines the first line that is not in the form `name = value`.
    fn look(&mut self, cx: &mut Context<Self>) {
        let code = self.editor.read(cx).value().clone();
        let mut start = 0;
        let mut found = None;
        for (index, line) in code.split('\n').enumerate() {
            if !line.trim().is_empty() && !line.contains('=') {
                found = Some((index, start..start + line.len()));
                break;
            }
            start += line.len() + 1;
        }
        self.problem = found.as_ref().map(|(index, _)| index + 1);
        let underline = HighlightStyle {
            underline: Some(UnderlineStyle {
                color: Some(cx.theme().colors.destructive),
                thickness: px(1.),
                wavy: true,
            }),
            ..HighlightStyle::default()
        };
        self.editor.update(cx, |editor, cx| {
            editor.set_marks(found.map(|(_, range)| (range, underline)), cx);
        });
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let (note, color) = match self.problem {
            Some(line) => (format!("Line {line} needs an ="), colors.destructive),
            None => ("No problems".into(), colors.muted_foreground),
        };
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .w_full()
            .max_w(px(400.))
            .child(
                div()
                    .h(px(120.))
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(colors.border)
                    .child(self.editor.clone()),
            )
            .child(div().text_color(color).child(note))
    }
}
