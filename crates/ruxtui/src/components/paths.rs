//! Files and folders of the user, from the dialog of the system or dropped on a control.

use std::{path::PathBuf, rc::Rc};

use gpui::{
    App, Entity, ExternalPaths, InteractiveElement, PathPromptOptions, StyleRefinement, Window,
};

pub(super) type PathsHandler = Rc<dyn Fn(&[PathBuf], &mut Window, &mut App)>;

/// What a control takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Accepts {
    pub folder: bool,
    pub multiple: bool,
}

impl Accepts {
    /// Opens the dialog of the system, one at a time: on macOS it leaves the window active.
    pub fn ask(
        self,
        asking: &Entity<bool>,
        on_choose: PathsHandler,
        window: &mut Window,
        cx: &mut App,
    ) {
        if asking.update(cx, |asking, _| std::mem::replace(asking, true)) {
            return;
        }
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: !self.folder,
            directories: self.folder,
            multiple: self.multiple,
            prompt: None,
        });
        let asking = asking.clone();
        window
            .spawn(cx, async move |cx| {
                let answer = answer.await;
                // The window can close before the user answers.
                let _ = cx.update(|window, cx| {
                    asking.update(cx, |asking, _| *asking = false);
                    if let Ok(Ok(Some(paths))) = answer
                        && !paths.is_empty()
                    {
                        on_choose(&paths, window, cx);
                    }
                });
            })
            .detach();
    }

    fn take(self, dropped: &ExternalPaths) -> Vec<PathBuf> {
        let paths = dropped.paths().iter();
        paths
            .filter(|path| path.is_dir() == self.folder)
            .take(if self.multiple { usize::MAX } else { 1 })
            .cloned()
            .collect()
    }

    /// Takes the files or the folders dropped on `element`, which changes to `over` while
    /// they are above it.
    pub fn drop_on<E: InteractiveElement>(
        self,
        element: E,
        over: impl Fn(StyleRefinement) -> StyleRefinement + 'static,
        on_choose: PathsHandler,
    ) -> E {
        element
            .can_drop(move |dragged, _, _| {
                let paths = dragged.downcast_ref::<ExternalPaths>();
                paths.is_some_and(|paths| !self.take(paths).is_empty())
            })
            .drag_over::<ExternalPaths>(move |style, _, _, _| over(style))
            .on_drop(move |paths: &ExternalPaths, window, cx| {
                on_choose(&self.take(paths), window, cx);
            })
    }
}
