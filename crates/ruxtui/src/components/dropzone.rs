use std::{path::PathBuf, rc::Rc};

use gpui::{
    App, CursorStyle, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StyleRefinement, Styled, Window, div, prelude::*, rems,
};

use super::{
    Icon, IconName, focus,
    paths::{Accepts, PathsHandler},
};
use crate::{
    ActiveTheme,
    tokens::{TextToken as _, space, text, weight},
};

/// Area that takes files dropped on it. A click, Enter or Space open the dialog of the
/// system, for who does not drag.
///
/// It only hands the paths over: show the files with
/// [`Attachment`](super::Attachment). It takes every kind of file, so check them in
/// [`on_choose`](Self::on_choose). For a single path in a form, use
/// [`FileField`](super::FileField).
///
/// [`Styled`] methods adjust it, for example `.h(px(240.))`.
///
/// ```
/// # use ruxtui::Dropzone;
/// Dropzone::new("photos", "Drop photos here or click to choose")
///     .description("PNG or JPG, up to 10 MB")
///     .multiple(true)
///     .on_choose(|paths, _window, _cx| println!("{paths:?}"));
/// ```
#[derive(IntoElement)]
pub struct Dropzone {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    icon: IconName,
    accepts: Accepts,
    disabled: bool,
    on_choose: Option<PathsHandler>,
    style: StyleRefinement,
}

impl Dropzone {
    /// Creates an area for one file. The `id` must be unique in the window.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            icon: IconName::Upload,
            accepts: Accepts::default(),
            disabled: false,
            on_choose: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds text under the title, such as the files that it takes.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }

    /// Takes folders instead of files.
    pub fn folder(mut self, folder: bool) -> Self {
        self.accepts.folder = folder;
        self
    }

    /// Takes more than one at a time. Otherwise it takes the first one.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.accepts.multiple = multiple;
        self
    }

    /// When disabled, it takes neither focus, clicks nor files.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with what the user dropped or chose. There is always at least one path.
    pub fn on_choose(
        mut self,
        handler: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_choose = Some(Rc::new(handler));
        self
    }
}

impl Styled for Dropzone {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Dropzone {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus::handle(&self.id, window, cx);
        let focus_visible = !self.disabled && focus::is_visible(&focus, window);
        let asking = window.use_keyed_state((self.id.clone(), "asking"), cx, |_, _| false);
        let theme = cx.theme();
        let colors = &theme.colors;
        let (ring, muted) = (colors.ring, colors.muted);
        let accepts = self.accepts;

        let mut zone = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.title.clone())
            .when_some(self.description.clone(), |this, text| {
                this.aria_description(text)
            })
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::XS)
            .w_full()
            .p(space::XL)
            .rounded(theme.radius_xl())
            .border_1()
            .border_dashed()
            .border_color(if focus_visible { ring } else { colors.input })
            .text_center()
            .text_token(text::BASE);
        zone.style().refine(&self.style);
        let zone = zone
            .when(focus_visible, |this| {
                this.child(focus::ring(ring.opacity(0.5), theme.radius_xl()))
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(rems(2.))
                    .mb(space::SM)
                    .rounded(theme.radius)
                    .bg(muted)
                    .child(Icon::new(self.icon)),
            )
            .child(div().font_weight(weight::MEDIUM).child(self.title))
            .children(
                self.description
                    .map(|text| div().text_color(colors.muted_foreground).child(text)),
            );
        if self.disabled {
            return zone.opacity(0.5).cursor(CursorStyle::OperationNotAllowed);
        }
        let zone = focus::track(zone, &focus, cx)
            .cursor_pointer()
            .hover(move |style| style.bg(muted.opacity(0.5)));
        let Some(on_choose) = self.on_choose else {
            return zone;
        };
        let choose = on_choose.clone();
        let zone =
            zone.on_click(move |_, window, cx| accepts.ask(&asking, choose.clone(), window, cx));
        let over = move |style: StyleRefinement| style.border_color(ring).bg(muted);
        accepts.drop_on(zone, over, on_choose)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{ExternalPaths, FileDropEvent, TestAppContext, VisualTestContext, px};

    use super::*;
    use crate::components::testing::{click, draw, measure, press};

    type Paths = Rc<RefCell<Vec<PathBuf>>>;

    fn open(
        cx: &mut TestAppContext,
        change: fn(Dropzone) -> Dropzone,
    ) -> (Paths, &mut VisualTestContext) {
        let paths = Paths::default();
        let state = paths.clone();
        let cx = draw(cx, move || {
            let state = state.clone();
            let zone = Dropzone::new("files", "Drop files here").description("Up to 10 MB");
            div()
                .w(px(300.))
                .child(change(zone).on_choose(move |paths, _, _| {
                    state.borrow_mut().extend_from_slice(paths);
                }))
        });
        (paths, cx)
    }

    fn drop_paths(cx: &mut VisualTestContext, paths: &[PathBuf]) {
        let position = cx.debug_bounds("subject").expect("painted").center();
        cx.simulate_event(FileDropEvent::Entered {
            position,
            paths: ExternalPaths(paths.iter().cloned().collect()),
        });
        cx.simulate_event(FileDropEvent::Submit { position });
    }

    fn here() -> PathBuf {
        env!("CARGO_MANIFEST_DIR").into()
    }

    #[gpui::test]
    fn takes_the_files_dropped_on_it(cx: &mut TestAppContext) {
        let files = [here().join("Cargo.toml"), here().join("src/lib.rs")];
        let (paths, cx) = open(cx, |zone| zone);
        drop_paths(cx, &files);
        assert_eq!(*paths.borrow(), files[..1], "only one");

        let (paths, cx) = open(cx, |zone| zone.multiple(true));
        drop_paths(cx, &files);
        assert_eq!(*paths.borrow(), files);

        let (paths, cx) = open(cx, |zone| zone.folder(true).icon(IconName::Folder));
        drop_paths(cx, &files);
        assert!(paths.borrow().is_empty());
        drop_paths(cx, &[here()]);
        assert_eq!(*paths.borrow(), [here()]);
    }

    #[gpui::test]
    fn a_click_and_the_keyboard_open_the_dialog(cx: &mut TestAppContext) {
        let (paths, cx) = open(cx, |zone| zone);
        click(cx, "subject");
        cx.simulate_path_prompt_response(|_| Some(vec!["one.txt".into()]));
        cx.run_until_parked();
        press(cx, "enter");
        cx.simulate_path_prompt_response(|_| Some(vec!["two.txt".into()]));
        cx.run_until_parked();
        assert_eq!(paths.borrow().len(), 2);
    }

    #[gpui::test]
    fn does_nothing_while_disabled(cx: &mut TestAppContext) {
        let (paths, cx) = open(cx, |zone| zone.disabled(true).h(px(200.)));
        assert_eq!(measure(cx), (300., 200.));
        click(cx, "subject");
        press(cx, "tab enter");
        drop_paths(cx, &[here().join("Cargo.toml")]);
        assert!(!cx.did_prompt_for_paths() && paths.borrow().is_empty());
    }

    #[gpui::test]
    fn shows_without_a_handler(cx: &mut TestAppContext) {
        let cx = draw(cx, || Dropzone::new("files", "Drop files here"));
        click(cx, "subject");
        assert!(!cx.did_prompt_for_paths());
    }
}
