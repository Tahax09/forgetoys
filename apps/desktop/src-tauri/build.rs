fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "dashboard_snapshot",
            "set_utility_enabled",
            "set_appearance",
            "set_menu_bar",
        ]),
    ))
    .expect("generate desktop build metadata");
}
