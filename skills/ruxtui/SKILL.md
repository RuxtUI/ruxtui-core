---
name: ruxtui
description: Builds the interface of native desktop applications in Rust with RuxtUI, the component library for GPUI (crate `ruxtui`). Use it to set up an application, choose and compose components (buttons, forms, dialogs, menus, tables, sidebars, settings, chat, charts), keep state, change the theme, or fix an interface written with RuxtUI or GPUI. Use it when `ruxtui` or `gpui` is in Cargo.toml, or when someone asks for a desktop interface in Rust that looks like shadcn/ui.
license: Apache-2.0
---

# RuxtUI

RuxtUI is a library of native components for GPUI, the Rust framework of the Zed editor. There is no HTML, CSS, JSX or webview. The look follows shadcn/ui, but the API does not: do not translate React code by analogy.

## Look up the API first

A method that sounds right but does not exist is the most common mistake. Before you use a component, read its page. It ends with the full API and has complete examples.

| What you need | Where |
| --- | --- |
| Tools for search, API, examples and icons | The MCP server `https://ruxtui.com/mcp`, if it is connected |
| One component | `https://ruxtui.com/docs/components/<name>.md`, such as `data-table.md` |
| Every page | `https://ruxtui.com/llms.txt` |
| Without a network | `cargo doc -p ruxtui --no-deps`, or the source of the crate in `~/.cargo/registry/src` |

Look at the version of `ruxtui` in `Cargo.lock` too. A page says when its component comes only in the next version.

## Read next

- [references/components.md](references/components.md): which component to use for each need. Read it before you build anything by hand.
- [references/recipes.md](references/recipes.md): complete code for a form, a confirmation, a list with actions, work in the background and a window with a sidebar. Every block compiles.
- [references/design.md](references/design.md): layout, spacing, color and texts of a desktop application. Read it when you create a screen.

## Set up

```bash
cargo add ruxtui gpui@0.3.0 gpui_platform@0.3.0
```

The application and RuxtUI must use the same version of GPUI.

```rust,no_run
use gpui::{Context, IntoElement, Render, Window, WindowOptions, prelude::*};
use ruxtui::{Button, app_root};

#[derive(Default)]
struct Counter {
    count: usize,
}

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app_root(cx).flex().items_center().justify_center().child(
            Button::new("count", format!("Clicked {} times", self.count)).on_click(cx.listener(
                |this, _, _, cx| {
                    this.count += 1;
                    cx.notify();
                },
            )),
        )
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        ruxtui::init(cx).expect("failed to initialize RuxtUI");
        cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|_| Counter::default())
        })
        .detach_and_log_err(cx);
    });
}
```

## Rules

1. **Call `ruxtui::init(cx)` once, before the first window.** Without it there is no theme, font or keyboard shortcut.
2. **Build the root of each window from `app_root(cx)`.** It sets the background, the text and the font, and it draws the toasts.
3. **The view keeps the state.** Components are builders, made again on every render. Pass the current value, change it in the callback and call `cx.notify()`. Without `cx.notify()` the screen does not change.
4. **Text fields keep their own text.** Create `Input`, `Textarea` and `NumberInput` once with `cx.new`, keep the `Entity` in the view and add a clone of it on render. Creating one inside `render` loses the text on every frame.
5. **Callbacks come from `cx.listener`.** A few handlers do not take an event, such as `on_close` of a dialog. There, use `cx.weak_entity()` and `update`.
6. **Ids are unique in the window.** In a list, make the id from the data, such as `("row", item.id)`, not from the position.
7. **Colors come from `cx.theme().colors`** and spacing from `ruxtui::tokens::space`. A fixed color breaks one of the two themes.
8. **Use the component before drawing it with `div`.** A `div` has no focus, keyboard or name for screen readers.
9. **Never block `render` or a callback.** Files, network and heavy work go to `cx.background_executor()`, inside `cx.spawn`.

## Common mistakes

| Wrong | Right |
| --- | --- |
| `Button::new("Save")` | `Button::new("save", "Save")`: the id comes first |
| `.variant("outline")` | `.variant(ButtonVariant::Outline)` |
| `Input::new(..)` inside `render` | `cx.new(\|cx\| Input::new("Name", cx))` in the constructor of the view |
| `Dialog` added only while it is open | Always add it, with `.open(self.open)`, so that it can animate and give the focus back |
| `rgb(0x171717)` for text | `cx.theme().colors.foreground`, or nothing: text inherits it |
| `Table` with thousands of rows | `DataTable` or `VirtualList`, which draw only the rows on screen |
| An icon from an SVG file | `IconName::Trash`: every Lucide icon is there, and only the ones you use go in the program |
| `.shortcut("ctrl-s")` | `.shortcut("secondary-s")`, which is Ctrl on Windows and Linux and Command on macOS |

## Before you finish

- `cargo check` passes. If a method does not exist, read the page of the component instead of guessing another name.
- The screen works with Tab, Enter and Escape alone.
- It looks right in both themes: `Theme::for_mode(ThemeMode::Dark).apply(cx)`.
- Empty, loading and error states exist: `EmptyState`, `Skeleton` or `Spinner`, and `Alert` or the `error` of a `Field`.
