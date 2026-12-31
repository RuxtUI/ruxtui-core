fn main() {
    // GPUI takes the icon of the window from the resource with the number 1.
    embed_resource::compile_for("assets/icon.rc", ["ruxtui-showcase"], embed_resource::NONE)
        .manifest_optional()
        .expect("failed to add the icon");
}
