use gpui::{
    AnyElement, App, Div, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    Styled, Window, div, prelude::*,
};

use super::{Avatar, Bubble, BubbleVariant};
use crate::{
    ActiveTheme,
    tokens::{ControlSize, TextToken as _, space, text, weight},
};

/// One message of a conversation: its bubbles, who wrote it and what goes around them.
///
/// Screen readers announce the author and the text of the bubbles. For an answer made of
/// your own elements, add them as children of a [`Bubble`] and describe them in its text,
/// or add them here.
///
/// ```
/// # use ruxtui::{Avatar, Bubble, BubbleVariant, Message};
/// Message::new("message-1", "Ana Souza")
///     .avatar(Avatar::new("ana", "Ana Souza"))
///     .header("Ana Souza")
///     .bubble(Bubble::new("Are we still on for today?").variant(BubbleVariant::Secondary));
/// Message::new("message-2", "You").outgoing(true).bubble(Bubble::new("Yes!"));
/// ```
#[derive(IntoElement)]
pub struct Message {
    id: ElementId,
    author: SharedString,
    outgoing: bool,
    avatar: Option<Avatar>,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
    /// Text of the bubbles.
    text: String,
    /// Whether there is a bubble with padding, to line the header and the footer up.
    has_padding: bool,
    children: Vec<AnyElement>,
}

impl Message {
    /// Creates a message without content. Screen readers announce `author`. The `id` must
    /// be unique in the window.
    pub fn new(id: impl Into<ElementId>, author: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            author: author.into(),
            outgoing: false,
            avatar: None,
            header: None,
            footer: None,
            text: String::new(),
            has_padding: false,
            children: Vec::new(),
        }
    }

    /// Puts it on the right, for what the user of the app wrote.
    pub fn outgoing(mut self, outgoing: bool) -> Self {
        self.outgoing = outgoing;
        self
    }

    /// Shows the author beside the last bubble.
    pub fn avatar(mut self, avatar: Avatar) -> Self {
        self.avatar = Some(avatar);
        self
    }

    /// Adds small text above the bubbles, such as the name of the author.
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// Adds small text or buttons under the bubbles, such as the time or a copy button.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Adds a bubble under the others.
    pub fn bubble(mut self, bubble: Bubble) -> Self {
        if !self.text.is_empty() && !bubble.text.is_empty() {
            self.text.push('\n');
        }
        self.text.push_str(&bubble.text);
        self.has_padding |= bubble.variant != BubbleVariant::Ghost;
        self.children.push(bubble.into_any_element());
        self
    }
}

impl ParentElement for Message {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Message {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = cx.theme().colors.muted_foreground;
        let has_avatar = self.avatar.is_some();
        let outgoing = self.outgoing;
        let has_padding = self.has_padding;
        let row = |this: Div| {
            let this = this.flex().w_full().min_w_0().gap(space::SM);
            if outgoing {
                this.flex_row_reverse()
            } else {
                this
            }
        };
        // Leaves the width of the avatar free, so that it lines up with the bubbles.
        let line = |content: AnyElement| {
            row(div())
                .when(has_avatar, |this| {
                    this.child(div().flex_none().w(ControlSize::Md.height()))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .when(has_padding, |this| this.px(space::MD))
                        .text_token(text::XS)
                        .font_weight(weight::MEDIUM)
                        .text_color(color)
                        .child(content),
                )
        };

        div()
            .id(self.id)
            .role(Role::Article)
            .aria_label(self.author)
            .when(!self.text.is_empty(), |this| {
                this.aria_description(self.text)
            })
            .flex()
            .flex_col()
            .gap(space::SM)
            .w_full()
            .min_w_0()
            .children(self.header.map(line))
            .child(
                row(div())
                    .items_end()
                    .children(self.avatar.map(|avatar| div().flex_none().child(avatar)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(space::SM)
                            .map(|this| {
                                if outgoing {
                                    this.items_end()
                                } else {
                                    this.items_start()
                                }
                            })
                            .children(self.children),
                    ),
            )
            .children(self.footer.map(line))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, px};

    use super::*;
    use crate::components::testing::{draw, measure, size_of};

    const BUBBLE: &str = "ruxtui-bubble";

    #[gpui::test]
    fn a_bubble_is_as_wide_as_its_text_up_to_a_limit(cx: &mut TestAppContext) {
        for variant in [
            BubbleVariant::Default,
            BubbleVariant::Secondary,
            BubbleVariant::Tinted,
            BubbleVariant::Outline,
            BubbleVariant::Destructive,
        ] {
            let width = |cx: &mut TestAppContext, text: &'static str| {
                let cx = draw(cx, move || {
                    div()
                        .w(px(400.))
                        .child(Message::new("m", "Ana").bubble(Bubble::new(text).variant(variant)))
                });
                size_of(cx, BUBBLE)
            };
            let (short, one_line) = width(cx, "Hi");
            assert!(short < 80., "{variant:?}: {short}");
            let (long, lines) = width(
                cx,
                "A long message that needs more than one line to fit in here.",
            );
            assert!(long <= 320., "{variant:?}: {long}");
            assert!(lines > one_line);
        }
    }

    #[gpui::test]
    fn an_answer_without_a_bubble_takes_the_width(cx: &mut TestAppContext) {
        let cx = draw(cx, || {
            div().w(px(400.)).child(
                Message::new("m", "Assistant")
                    .bubble(Bubble::new("Sure.").variant(BubbleVariant::Ghost))
                    .footer("Now"),
            )
        });
        assert_eq!(size_of(cx, BUBBLE).0, 400.);
    }

    #[gpui::test]
    fn the_side_depends_on_who_wrote_it(cx: &mut TestAppContext) {
        for outgoing in [false, true] {
            let cx = draw(cx, move || {
                div().w(px(400.)).child(
                    Message::new("m", "Ana")
                        .outgoing(outgoing)
                        .avatar(Avatar::new("avatar", "Ana"))
                        .header("Ana")
                        .footer("10:42")
                        .bubble(Bubble::new("Hi")),
                )
            });
            let message = cx.debug_bounds("subject").unwrap();
            let bubble = cx.debug_bounds(BUBBLE).unwrap();
            let gap = if outgoing {
                message.right() - bubble.right()
            } else {
                bubble.left() - message.left()
            };
            assert_eq!(gap, px(40.), "the avatar and the gap");
        }
    }

    #[gpui::test]
    fn reactions_make_room_under_the_bubble(cx: &mut TestAppContext) {
        let height = |cx: &mut TestAppContext, reactions: bool| {
            let cx = draw(cx, move || {
                let bubble = Bubble::new("Done").child("More");
                div()
                    .w(px(400.))
                    .child(Message::new("m", "Ana").bubble(if reactions {
                        bubble.reactions("+1")
                    } else {
                        bubble
                    }))
            });
            measure(cx).1
        };
        assert_eq!(height(cx, true) - height(cx, false), 18.);
    }

    #[test]
    fn announces_the_text_of_every_bubble() {
        let message = Message::new("m", "Ana")
            .bubble(Bubble::new("One"))
            .bubble(Bubble::new(""))
            .bubble(Bubble::new("Two"));
        assert_eq!(message.text, "One\nTwo");
    }
}
