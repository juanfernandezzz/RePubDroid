const COMMANDS: &[&str] = &[
    "open_document",
    "save_overwrite",
    "save_as_copy",
    "register_listener",
    "remove_listener",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
