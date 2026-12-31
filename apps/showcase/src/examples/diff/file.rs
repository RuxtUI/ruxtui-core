use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};
use ruxtui::Diff;

const BEFORE: &str = r#"[server]
host = "localhost"
port = 80
workers = 4
timeout = 30

[log]
level = "info"
file = "server.log"
color = true

[cache]
size = 256
folder = "/var/cache/server"
"#;

const AFTER: &str = r#"[server]
host = "0.0.0.0"
port = 8080
workers = 4
timeout = 30

[log]
level = "info"
file = "server.log"
color = true

[cache]
size = 256
folder = "/var/cache/server"
compress = true
"#;

pub struct Example;

impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .max_w(px(520.))
            .child(Diff::new("config", BEFORE, AFTER).title("server.toml"))
    }
}
