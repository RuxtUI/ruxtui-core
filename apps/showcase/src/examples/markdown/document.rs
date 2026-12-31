use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::Markdown;

const NOTES: &str = r#"# Release notes

Version 1.4 opens large files **three times faster**. Read [how it works](https://ruxtui.com/docs).

## What changed

- The search ignores accents
- `Ctrl+P` opens any file
  - Type a line number after the name, as in `main.rs:40`
- ~~Autosave~~ moved to the settings

> Projects of older versions keep working.

## Try it

```rust
fn main() {
    println!("Hello from the new version");
}
```

| System | Size |
| --- | ---: |
| Windows | 14 MB |
| Linux | 12 MB |

- [x] Windows
- [ ] macOS
"#;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .max_w(px(520.))
            .child(Markdown::new("notes", NOTES))
    }
}
