fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().plugin(
        "article-capture",
        tauri_build::InlinedPlugin::new().commands(&["article_capture_result"]),
    ))
    .expect("could not build Tauri capabilities")
}
