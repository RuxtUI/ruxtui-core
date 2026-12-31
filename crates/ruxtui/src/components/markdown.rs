use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontStyle, HighlightStyle, InteractiveText, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, StrikethroughStyle, Styled, StyledText, Toggled,
    UnderlineStyle, Window, div, prelude::*, px, rems,
};

use super::{
    CopyButton, ScrollArea, ScrollAxes, Separator, Table, TableCell, TableColumn, checkbox, focus,
    typography::monospace,
};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextSize, TextToken as _, space, text, weight},
};

mod parse;
use parse::{Block, Inline, Item, parse};

type LinkHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Text written in Markdown, with the look of the other components.
///
/// It reads [CommonMark](https://commonmark.org) and the tables, task lists and
/// strikethrough of GitHub. HTML shows as it is written, and an image shows as a link with
/// its description. Text that is still arriving can be drawn at any point.
///
/// Links open in the browser, and only `http`, `https` and `mailto` do, because the text may
/// come from someone else. Tab reaches them.
///
/// ```
/// # use ruxtui::Markdown;
/// Markdown::new("notes", "# Release notes\n\nNow with **tables** and [docs](https://ruxtui.com).");
/// ```
#[derive(IntoElement)]
pub struct Markdown {
    id: ElementId,
    source: SharedString,
    on_link: Option<LinkHandler>,
}

impl Markdown {
    /// Creates the text. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, source: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            on_link: None,
        }
    }

    /// Replaces what a link does. It is called with the address, whatever its scheme is, so
    /// check it before opening anything.
    pub fn on_link(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_link = Some(Rc::new(handler));
        self
    }
}

fn is_safe(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| {
        ["http", "https", "mailto"]
            .iter()
            .any(|safe| scheme.eq_ignore_ascii_case(safe))
    })
}

struct Parsed {
    source: SharedString,
    blocks: Rc<[Block]>,
}

fn heading_text(level: usize) -> TextSize {
    let size = |size: f32, line_height: f32| TextSize {
        size: rems(size),
        line_height: rems(line_height),
    };
    match level {
        1 => size(1.5, 2.),
        2 => size(1.25, 1.75),
        3 => text::LG,
        _ => text::BASE,
    }
}

struct Painter<'a> {
    on_link: LinkHandler,
    window: &'a mut Window,
    cx: &'a mut App,
}

impl Painter<'_> {
    fn blocks(&mut self, id: &ElementId, blocks: &[Block]) -> Vec<AnyElement> {
        blocks
            .iter()
            .enumerate()
            .map(|(index, block)| self.block((id.clone(), index.to_string()).into(), index, block))
            .collect()
    }

    fn block(&mut self, id: ElementId, index: usize, block: &Block) -> AnyElement {
        let colors = &self.cx.theme().colors;
        match block {
            Block::Heading(level, title) => div()
                .id(id.clone())
                .role(Role::Heading)
                .aria_level(*level)
                .aria_label(title.text.clone())
                .text_token(heading_text(*level))
                .font_weight(weight::SEMIBOLD)
                .when(index > 0, |this| this.mt(space::SM))
                .child(self.inline(&id, title))
                .into_any_element(),
            Block::Paragraph(inline) => div()
                .id(id.clone())
                .role(Role::Paragraph)
                .aria_label(inline.text.clone())
                .child(self.inline(&id, inline))
                .into_any_element(),
            Block::Quote(blocks) => {
                let quote = div()
                    .flex()
                    .flex_col()
                    .gap(space::MD)
                    .pl(space::LG)
                    .border_l_2()
                    .border_color(colors.border)
                    .text_color(colors.muted_foreground);
                quote.children(self.blocks(&id, blocks)).into_any_element()
            }
            Block::Rule => Separator::horizontal().into_any_element(),
            Block::Code { language, text } => self.code(id, language, text),
            Block::List { start, items } => self.list(id, *start, items),
            Block::Table { columns, rows } => {
                let titles: Vec<_> = columns.iter().map(|column| column.title.as_ref()).collect();
                let mut table = Table::new(id.clone(), titles.join(", "));
                for column in columns {
                    let title = TableColumn::new(column.title.clone());
                    table = table.column(if column.align_end {
                        title.align_end()
                    } else {
                        title
                    });
                }
                for (row, cells) in rows.iter().enumerate() {
                    let cells: Vec<_> = cells
                        .iter()
                        .enumerate()
                        .map(|(column, cell)| {
                            let id = (id.clone(), format!("{row}-{column}")).into();
                            TableCell::element(self.inline(&id, cell)).label(cell.text.clone())
                        })
                        .collect();
                    table = table.row(cells);
                }
                table.into_any_element()
            }
        }
    }

    fn code(&mut self, id: ElementId, language: &SharedString, code: &SharedString) -> AnyElement {
        let theme = self.cx.theme();
        let colors = &theme.colors;
        let name = if language.is_empty() {
            "Code".into()
        } else {
            language.clone()
        };
        let text = div()
            .px(space::LG)
            .pb(space::MD)
            .text_token(text::SM)
            .whitespace_nowrap()
            .child(code.clone());
        div()
            .id(id)
            .debug_selector(|| "ruxtui-markdown-code".into())
            .flex()
            .flex_col()
            .rounded(theme.radius)
            .bg(colors.muted.opacity(0.5))
            .border_1()
            .border_color(colors.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl(space::LG)
                    .pr(space::XS)
                    .py(space::XS)
                    .text_token(text::XS)
                    .text_color(colors.muted_foreground)
                    .child(language.clone())
                    .child(CopyButton::new("copy", code.clone()).size(ControlSize::Sm)),
            )
            .child(
                ScrollArea::new("code", name)
                    .axes(ScrollAxes::Horizontal)
                    .child(monospace(text, self.cx)),
            )
            .into_any_element()
    }

    fn list(&mut self, id: ElementId, start: Option<u64>, items: &[Item]) -> AnyElement {
        let last = start.map(|start| start.saturating_add(items.len() as u64));
        let width = rems(last.map_or(0.9, |last| 0.6 * last.to_string().len() as f32 + 0.3));
        let count = items.len();
        let rows: Vec<_> = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let color = self.cx.theme().colors.muted_foreground;
                let marker = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .min_w(width)
                    .h(text::BASE.line_height)
                    .text_color(color);
                let marker = match (item.checked, start) {
                    (Some(done), _) => marker.child(checkbox::indicator(
                        if done { Toggled::True } else { Toggled::False },
                        false,
                        self.cx,
                    )),
                    (None, Some(start)) => marker
                        .justify_end()
                        .child(format!("{}.", start.saturating_add(index as u64))),
                    (None, None) => marker.child(div().size(rems(0.3125)).rounded_full().bg(color)),
                };
                let id = ElementId::from((id.clone(), index.to_string()));
                div()
                    .id(index)
                    .role(Role::ListItem)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .when_some(item.checked, |this, done| {
                        this.aria_toggled(if done { Toggled::True } else { Toggled::False })
                    })
                    .flex()
                    .gap(space::SM)
                    .child(marker)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(space::SM)
                            .children(self.blocks(&id, &item.blocks)),
                    )
            })
            .collect();
        div()
            .id(id)
            .role(Role::List)
            .flex()
            .flex_col()
            .gap(space::SM)
            .children(rows)
            .into_any_element()
    }

    fn inline(&mut self, id: &ElementId, inline: &Inline) -> AnyElement {
        let handles: Vec<_> = (0..inline.links.len())
            .map(|link| {
                let id = (id.clone(), format!("link-{link}")).into();
                focus::handle(&id, self.window, self.cx)
            })
            .collect();
        let focused = handles
            .iter()
            .position(|handle| focus::is_visible(handle, self.window));
        let theme = self.cx.theme();
        let colors = &theme.colors;
        let highlights = inline.spans.iter().map(|(range, look)| {
            let is_focused = look.link.is_some() && look.link == focused;
            let style = HighlightStyle {
                font_weight: look.bold.then_some(weight::SEMIBOLD),
                font_style: look.italic.then_some(FontStyle::Italic),
                background_color: if is_focused {
                    Some(colors.ring.opacity(0.5))
                } else {
                    look.code.then_some(colors.muted)
                },
                underline: look.link.map(|_| UnderlineStyle {
                    thickness: px(1.),
                    ..UnderlineStyle::default()
                }),
                strikethrough: look.strikethrough.then(|| StrikethroughStyle {
                    thickness: px(1.),
                    ..StrikethroughStyle::default()
                }),
                ..HighlightStyle::default()
            };
            (range.clone(), style)
        });
        let mono = theme.mono_font_family.clone();
        let families = inline
            .spans
            .iter()
            .filter(|(_, look)| look.code)
            .map(|(range, _)| (range.clone(), mono.clone()));
        let styled = StyledText::new(inline.text.clone())
            .with_highlights(highlights)
            .with_font_family_overrides(families);
        if inline.links.is_empty() {
            return styled.into_any_element();
        }

        let urls: Rc<[SharedString]> = inline.links.iter().map(|link| link.url.clone()).collect();
        let ranges = inline.links.iter().map(|link| link.range.clone()).collect();
        let on_link = self.on_link.clone();
        let text = InteractiveText::new("text", styled).on_click(ranges, {
            let urls = urls.clone();
            let on_link = on_link.clone();
            move |link, window, cx| on_link(&urls[link], window, cx)
        });
        // The text is a single element, so what the keyboard reaches is beside it.
        let stops = inline
            .links
            .iter()
            .zip(handles)
            .enumerate()
            .map(|(index, (link, focus))| {
                let (url, on_link) = (link.url.clone(), on_link.clone());
                let stop = div()
                    .id(("link", index))
                    .role(Role::Link)
                    .aria_label(inline.text[link.range.clone()].to_owned())
                    .absolute()
                    .size_0()
                    .on_click(move |_, window, cx| on_link(&url, window, cx));
                focus::track(stop, &focus, self.cx)
            });
        div()
            .id(id.clone())
            .relative()
            .child(text)
            .children(stops)
            .into_any_element()
    }
}

impl RenderOnce for Markdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let source = self.source;
        let parsed = window.use_keyed_state((self.id.clone(), "parsed"), cx, |_, _| Parsed {
            blocks: parse(&source).into(),
            source: source.clone(),
        });
        let blocks = parsed.update(cx, |parsed, _| {
            if parsed.source != source {
                parsed.blocks = parse(&source).into();
                parsed.source = source;
            }
            parsed.blocks.clone()
        });
        let mut painter = Painter {
            on_link: self.on_link.unwrap_or_else(|| {
                Rc::new(|url, _, cx| {
                    if is_safe(url) {
                        cx.open_url(url);
                    }
                })
            }),
            window,
            cx,
        };
        let children = painter.blocks(&self.id, &blocks);
        div()
            .id(self.id)
            .role(Role::Group)
            .flex()
            .flex_col()
            .gap(space::MD)
            .w_full()
            .min_w_0()
            .text_token(text::BASE)
            .children(children)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::TestAppContext;

    use super::*;
    use crate::components::testing::{draw, measure, press};

    const EVERYTHING: &str = "# One\n## Two\n### Three\n#### Four\n\nText with **bold**, `code`, \
        ~~old~~ and *more*.\n\n> Quote\n\n1. First\n   - [x] Done\n   - Dot\n\n---\n\n\
        ```rust\nlet a = 1;\n```\n\n| A | B |\n| --- | ---: |\n| a | [b](https://b.dev) |";

    #[gpui::test]
    fn draws_every_block(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(400.)).child(Markdown::new("text", EVERYTHING))
        });
        assert!(measure(cx).1 > 400.);
        assert!(cx.debug_bounds("ruxtui-markdown-code").is_some());
    }

    #[gpui::test]
    fn follows_text_that_is_still_arriving(cx: &mut TestAppContext) {
        let source = Rc::new(RefCell::new("One"));
        let shown = source.clone();
        let cx = draw(cx, move || {
            div()
                .w(px(400.))
                .child(Markdown::new("text", *shown.borrow()))
        });
        let before = measure(cx).1;
        *source.borrow_mut() = "One\n\nTwo";
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(measure(cx).1 > before);
    }

    #[gpui::test]
    fn the_keyboard_opens_links(cx: &mut TestAppContext) {
        let opened = Rc::new(RefCell::new(Vec::new()));
        let log = opened.clone();
        let cx = draw(cx, move || {
            let log = log.clone();
            div().w(px(400.)).child(
                Markdown::new("text", "[a](https://a.dev) and [b](app:b)").on_link(
                    move |url, _, _| {
                        log.borrow_mut().push(url.to_string());
                    },
                ),
            )
        });
        press(cx, "tab enter tab enter");
        assert_eq!(*opened.borrow(), ["https://a.dev", "app:b"]);
    }

    #[gpui::test]
    fn a_click_opens_a_link(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div()
                .w(px(400.))
                .debug_selector(|| "text".into())
                .child(Markdown::new("text", "[a long enough link](https://a.dev)"))
        });
        let start = cx.debug_bounds("text").unwrap().origin + gpui::point(px(12.), px(10.));
        cx.simulate_click(start, gpui::Modifiers::default());
        assert_eq!(cx.opened_url().as_deref(), Some("https://a.dev"));
    }

    #[gpui::test]
    fn other_schemes_do_not_open(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div()
                .w(px(400.))
                .child(Markdown::new("text", "[a](file:///c:/secret)"))
        });
        press(cx, "tab enter");
        assert_eq!(cx.opened_url(), None);
    }

    #[test]
    fn knows_the_safe_schemes() {
        for url in ["https://a.dev", "HTTP://a.dev", "mailto:a@b.dev"] {
            assert!(is_safe(url), "{url}");
        }
        for url in [
            "file:///c:/a",
            "javascript:alert(1)",
            "/docs",
            "ms-settings:",
        ] {
            assert!(!is_safe(url), "{url}");
        }
    }
}
