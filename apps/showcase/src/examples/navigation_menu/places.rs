use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use ruxtui::{IconName, NavigationItem, NavigationLink, NavigationMenu};

pub struct Example {
    place: &'static str,
}

impl Default for Example {
    fn default() -> Self {
        Self { place: "Home" }
    }
}

impl Example {
    fn link(
        &self,
        icon: IconName,
        title: &'static str,
        description: &'static str,
        cx: &Context<Self>,
    ) -> NavigationLink {
        NavigationLink::new(title)
            .icon(icon)
            .description(description)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.place = title;
                cx.notify();
            }))
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let link = |icon, title, description| self.link(icon, title, description, cx);
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_6()
            .child(
                NavigationMenu::new("places", "Main")
                    .item(
                        NavigationItem::new("Home")
                            .current(self.place == "Home")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.place = "Home";
                                cx.notify();
                            })),
                    )
                    .item(
                        NavigationItem::new("Library")
                            .columns(2)
                            .link(link(IconName::Disc, "Albums", "Everything you saved."))
                            .link(link(IconName::User, "Artists", "The ones you follow."))
                            .link(link(IconName::ListMusic, "Playlists", "Made by you."))
                            .link(link(IconName::Download, "Downloads", "To hear offline.")),
                    )
                    .item(
                        NavigationItem::new("Explore")
                            .link(link(IconName::Radio, "Radio", "Live stations."))
                            .link(link(IconName::Sparkles, "New music", "Out this week.")),
                    ),
            )
            .child(format!("You are in {}.", self.place))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::{activate, open};

    #[gpui::test]
    fn goes_to_a_place(cx: &mut TestAppContext) {
        let (example, cx) = open(cx, |_| Example::default());
        cx.simulate_keystrokes("tab right down down");
        activate(cx, 0);
        assert_eq!(example.read_with(cx, |example, _| example.place), "Artists");
    }
}
