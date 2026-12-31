use std::sync::Arc;

use gpui::{Context, ImageFormat, IntoElement, Render, Window, div, prelude::*};
use ruxtui::Image;

const LAKE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 480" width="1280" height="960">
<path fill="#f7c59f" d="M0 0h640v480H0z"/>
<circle cx="430" cy="190" r="54" fill="#fff1d6"/>
<path fill="#8a6f8f" d="M0 260 130 130l110 110 90-80 170 150 140-90v200H0z"/>
<path fill="#4b4b6b" d="M0 330 180 220l150 110 130-70 180 90v130H0z"/>
<path fill="#5f7d95" d="M0 350h640v130H0z"/>
<path fill="#fff1d6" opacity=".5" d="M390 370h80v6h-80zM404 392h52v6h-52zM414 414h32v6h-32z"/>
</svg>"##;

pub struct Example {
    lake: Arc<gpui::Image>,
}

impl Default for Example {
    fn default() -> Self {
        Self {
            lake: Arc::new(gpui::Image::from_bytes(ImageFormat::Svg, LAKE.into())),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let photo = |id, ratio| Image::new(id, "A lake at sunrise", self.lake.clone()).ratio(ratio);
        div()
            .flex()
            .items_start()
            .gap_4()
            .w_full()
            .child(div().flex_1().child(photo("wide", 16. / 9.)))
            .child(div().flex_1().child(photo("standard", 4. / 3.)))
            .child(div().flex_1().child(photo("square", 1.)))
    }
}
