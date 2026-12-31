use std::{mem, ops::Range};

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use gpui::SharedString;

/// Quotes and lists nested deeper than this join the one around them, so that no text can
/// overflow the stack.
const MAX_DEPTH: usize = 12;

#[derive(Debug, PartialEq)]
pub(super) enum Block {
    Heading(usize, Inline),
    Paragraph(Inline),
    Code {
        language: SharedString,
        text: SharedString,
    },
    Quote(Vec<Block>),
    List {
        /// Number of the first item. Without it, the list has dots.
        start: Option<u64>,
        items: Vec<Item>,
    },
    Table {
        columns: Vec<Column>,
        rows: Vec<Vec<Inline>>,
    },
    Rule,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Item {
    pub checked: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, PartialEq)]
pub(super) struct Column {
    pub title: SharedString,
    pub align_end: bool,
}

/// Text of one paragraph with the parts that look different.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Inline {
    pub text: String,
    /// In order, without overlaps.
    pub spans: Vec<(Range<usize>, Look)>,
    pub links: Vec<Target>,
}

#[derive(Debug, PartialEq)]
pub(super) struct Target {
    pub range: Range<usize>,
    pub url: SharedString,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Look {
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub code: bool,
    /// Position in [`Inline::links`].
    pub link: Option<usize>,
}

enum Container {
    Root,
    Quote,
    List(Option<u64>, Vec<Item>),
    Item(Option<bool>),
}

struct Frame {
    container: Container,
    blocks: Vec<Block>,
}

struct Builder {
    /// The root is always there.
    frames: Vec<Frame>,
    inline: Inline,
    bold: usize,
    italic: usize,
    strikethrough: usize,
    link: Option<usize>,
    code: Option<(SharedString, String)>,
    columns: Vec<Column>,
    row: Vec<Inline>,
    rows: Vec<Vec<Inline>>,
}

pub(super) fn parse(source: &str) -> Vec<Block> {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut builder = Builder {
        frames: vec![Frame {
            container: Container::Root,
            blocks: Vec::new(),
        }],
        inline: Inline::default(),
        bold: 0,
        italic: 0,
        strikethrough: 0,
        link: None,
        code: None,
        columns: Vec::new(),
        row: Vec::new(),
        rows: Vec::new(),
    };
    for event in Parser::new_ext(source, options) {
        builder.event(event);
    }
    builder.end_paragraph();
    builder.frames.swap_remove(0).blocks
}

impl Builder {
    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => match &mut self.code {
                Some((_, code)) => code.push_str(&text),
                None => self.push(&text, false),
            },
            Event::Code(text) => self.push(&text, true),
            // Shown as it is written.
            Event::Html(text)
            | Event::InlineHtml(text)
            | Event::InlineMath(text)
            | Event::DisplayMath(text)
            | Event::FootnoteReference(text) => self.push(&text, false),
            Event::SoftBreak => self.push(" ", false),
            Event::HardBreak => self.push("\n", false),
            Event::Rule => self.block(Block::Rule),
            Event::TaskListMarker(done) => {
                if let Some(Frame {
                    container: Container::Item(checked),
                    ..
                }) = self.frames.last_mut()
                {
                    *checked = Some(done);
                }
            }
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Strong => self.bold += 1,
            Tag::Emphasis => self.italic += 1,
            Tag::Strikethrough => self.strikethrough += 1,
            Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => {
                // An image inside a link belongs to the link.
                if self.link.is_none() {
                    let start = self.inline.text.len();
                    self.link = Some(self.inline.links.len());
                    self.inline.links.push(Target {
                        range: start..start,
                        url: SharedString::from(dest_url.to_string()),
                    });
                }
            }
            Tag::CodeBlock(kind) => {
                self.end_paragraph();
                let language = match kind {
                    // Only the first word is the language.
                    CodeBlockKind::Fenced(info) => {
                        info.split([' ', ',']).next().unwrap_or_default().to_owned()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((language.into(), String::new()));
            }
            Tag::BlockQuote(_) => self.open(Container::Quote),
            Tag::List(start) => self.open(Container::List(start, Vec::new())),
            Tag::Item => self.open(Container::Item(None)),
            Tag::Table(alignments) => {
                self.end_paragraph();
                self.columns = alignments
                    .into_iter()
                    .map(|alignment| Column {
                        title: SharedString::default(),
                        align_end: alignment == Alignment::Right,
                    })
                    .collect();
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Strong => self.bold -= 1,
            TagEnd::Emphasis => self.italic -= 1,
            TagEnd::Strikethrough => self.strikethrough -= 1,
            TagEnd::Link => self.end_link(),
            TagEnd::Image => {
                // The image of a link ends before the link, which goes on.
                self.end_link();
            }
            TagEnd::Paragraph | TagEnd::HtmlBlock => self.end_paragraph(),
            TagEnd::Heading(level) => {
                let level = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                };
                let title = mem::take(&mut self.inline);
                self.block(Block::Heading(level, title));
            }
            TagEnd::CodeBlock => {
                if let Some((language, mut text)) = self.code.take() {
                    if text.ends_with('\n') {
                        text.pop();
                    }
                    self.block(Block::Code {
                        language,
                        text: text.into(),
                    });
                }
            }
            TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item => self.close(),
            TagEnd::TableCell => self.row.push(mem::take(&mut self.inline)),
            TagEnd::TableHead => {
                for (column, title) in self.columns.iter_mut().zip(self.row.drain(..)) {
                    column.title = title.text.into();
                }
            }
            TagEnd::TableRow => self.rows.push(mem::take(&mut self.row)),
            TagEnd::Table => {
                let table = Block::Table {
                    columns: mem::take(&mut self.columns),
                    rows: mem::take(&mut self.rows),
                };
                self.block(table);
            }
            _ => {}
        }
    }

    fn push(&mut self, text: &str, code: bool) {
        let start = self.inline.text.len();
        self.inline.text.push_str(text);
        let look = Look {
            bold: self.bold > 0,
            italic: self.italic > 0,
            strikethrough: self.strikethrough > 0,
            code,
            link: self.link,
        };
        if look != Look::default() && !text.is_empty() {
            self.inline
                .spans
                .push((start..self.inline.text.len(), look));
        }
    }

    fn end_link(&mut self) {
        let Some(link) = self.link.take() else {
            return;
        };
        // An image without a description would not show at all.
        if self.inline.links[link].range.start == self.inline.text.len() {
            let url = self.inline.links[link].url.clone();
            self.link = Some(link);
            self.push(&url, false);
            self.link = None;
        }
        self.inline.links[link].range.end = self.inline.text.len();
    }

    /// The text of a compact list has no paragraph around it, so other blocks end it too.
    fn end_paragraph(&mut self) {
        let inline = mem::take(&mut self.inline);
        let text = inline.text.trim_end();
        if text.is_empty() {
            return;
        }
        self.block(Block::Paragraph(inline));
    }

    fn block(&mut self, block: Block) {
        self.frames
            .last_mut()
            .expect("the root stays")
            .blocks
            .push(block);
    }

    fn open(&mut self, container: Container) {
        self.end_paragraph();
        self.frames.push(Frame {
            container,
            blocks: Vec::new(),
        });
    }

    fn close(&mut self) {
        self.end_paragraph();
        let depth = self.frames.len();
        let Some(Frame { container, blocks }) = self.frames.pop() else {
            return;
        };
        let parent = self.frames.last_mut().expect("the root stays");
        match container {
            Container::Item(checked) => {
                if let Container::List(_, items) = &mut parent.container {
                    items.push(Item { checked, blocks });
                }
            }
            Container::List(_, items) if depth > MAX_DEPTH => parent
                .blocks
                .extend(items.into_iter().flat_map(|item| item.blocks)),
            Container::List(start, items) => parent.blocks.push(Block::List { start, items }),
            Container::Quote if depth <= MAX_DEPTH => parent.blocks.push(Block::Quote(blocks)),
            Container::Quote | Container::Root => parent.blocks.extend(blocks),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Inline {
        Inline {
            text: text.into(),
            ..Inline::default()
        }
    }

    fn paragraph(source: &str) -> Inline {
        match parse(source).swap_remove(0) {
            Block::Paragraph(inline) => inline,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn reads_the_looks_of_a_paragraph() {
        let inline = paragraph("One **two *three*** `four` ~~five~~\nsix");
        assert_eq!(inline.text, "One two three four five six");
        let bold = Look {
            bold: true,
            ..Look::default()
        };
        assert_eq!(
            inline.spans,
            [
                (4..8, bold),
                (
                    8..13,
                    Look {
                        italic: true,
                        ..bold
                    }
                ),
                (
                    14..18,
                    Look {
                        code: true,
                        ..Look::default()
                    }
                ),
                (
                    19..23,
                    Look {
                        strikethrough: true,
                        ..Look::default()
                    }
                ),
            ]
        );
    }

    #[test]
    fn reads_links_and_images() {
        let inline = paragraph("See [the **docs**](https://a.dev) and ![](https://b.dev/c.png)");
        assert_eq!(inline.text, "See the docs and https://b.dev/c.png");
        let links: Vec<_> = inline
            .links
            .iter()
            .map(|link| (&inline.text[link.range.clone()], link.url.as_ref()))
            .collect();
        assert_eq!(
            links,
            [
                ("the docs", "https://a.dev"),
                ("https://b.dev/c.png", "https://b.dev/c.png")
            ]
        );
    }

    #[test]
    fn an_image_in_a_link_keeps_the_link() {
        let inline = paragraph("[![Badge](https://b.dev/c.png)](https://a.dev) after");
        assert_eq!(inline.links.len(), 1);
        assert_eq!(inline.links[0].url, "https://a.dev");
        assert_eq!(&inline.text[inline.links[0].range.clone()], "Badge");
    }

    #[test]
    fn reads_headings_code_and_rules() {
        assert_eq!(
            parse("## Title\n\n```rust,ignore\nlet a = 1;\n```\n\n---\n\n    indented"),
            [
                Block::Heading(2, text("Title")),
                Block::Code {
                    language: "rust".into(),
                    text: "let a = 1;".into()
                },
                Block::Rule,
                Block::Code {
                    language: "".into(),
                    text: "indented".into()
                },
            ]
        );
    }

    #[test]
    fn code_that_is_still_being_written_shows() {
        assert_eq!(
            parse("```rust\nlet a"),
            [Block::Code {
                language: "rust".into(),
                text: "let a".into()
            }]
        );
    }

    #[test]
    fn reads_nested_lists_and_tasks() {
        assert_eq!(
            parse("3. One\n   - [x] Done\n   - [ ] Open\n4. Two"),
            [Block::List {
                start: Some(3),
                items: vec![
                    Item {
                        checked: None,
                        blocks: vec![
                            Block::Paragraph(text("One")),
                            Block::List {
                                start: None,
                                items: vec![
                                    Item {
                                        checked: Some(true),
                                        blocks: vec![Block::Paragraph(text("Done"))]
                                    },
                                    Item {
                                        checked: Some(false),
                                        blocks: vec![Block::Paragraph(text("Open"))]
                                    },
                                ]
                            }
                        ]
                    },
                    Item {
                        checked: None,
                        blocks: vec![Block::Paragraph(text("Two"))]
                    },
                ]
            }]
        );
    }

    #[test]
    fn reads_tables() {
        assert_eq!(
            parse("| Name | Size |\n| --- | ---: |\n| a | 1 |"),
            [Block::Table {
                columns: vec![
                    Column {
                        title: "Name".into(),
                        align_end: false
                    },
                    Column {
                        title: "Size".into(),
                        align_end: true
                    },
                ],
                rows: vec![vec![text("a"), text("1")]]
            }]
        );
    }

    #[test]
    fn html_shows_as_text() {
        assert_eq!(paragraph("a <b>c</b>").text, "a <b>c</b>");
        assert_eq!(
            paragraph("<div>\nc\n</div>").text.trim(),
            "<div>\nc\n</div>"
        );
    }

    #[test]
    fn deep_nesting_is_cut() {
        fn depth(blocks: &[Block]) -> usize {
            blocks
                .iter()
                .map(|block| match block {
                    Block::Quote(blocks) => 1 + depth(blocks),
                    _ => 0,
                })
                .max()
                .unwrap_or(0)
        }
        let blocks = parse(&format!("{}deep", "> ".repeat(5_000)));
        assert!(depth(&blocks) <= MAX_DEPTH);
    }

    #[test]
    fn nothing_gives_nothing() {
        assert!(parse(" \n\n").is_empty());
    }
}
