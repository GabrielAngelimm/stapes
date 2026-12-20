//! Gives the engine's executable its name, version, icons and manifest.

// Printing is how a build script talks to Cargo.
#![allow(clippy::print_stdout)]

use std::io;

use tauri_winres::WindowsResource;

const MANIFEST: &str = "stapes-engine.manifest";

/// By resource id. Windows shows the first as the program's own; the others are for the tray
/// (`TRAY_ICONS` in `src/shell.rs`).
const ICONS: [(&str, &str); 5] = [
    ("1", "../../apps/ui/src-tauri/icons/icon.ico"),
    ("2", "assets/tray/idle-dark.ico"),
    ("3", "assets/tray/idle-light.ico"),
    ("4", "assets/tray/protecting-dark.ico"),
    ("5", "assets/tray/protecting-light.ico"),
];

fn main() -> io::Result<()> {
    let mut resource = WindowsResource::new();
    resource
        // Task Manager lists programs by their description.
        .set("FileDescription", "Stapes")
        .set("ProductName", "Stapes")
        .set("LegalCopyright", "Copyright (c) 2026 Stapes")
        .set_manifest_file(MANIFEST);
    println!("cargo:rerun-if-changed={MANIFEST}");
    for (id, icon) in ICONS {
        resource.set_icon_with_id(icon, id);
        println!("cargo:rerun-if-changed={icon}");
    }
    resource.compile()
}
