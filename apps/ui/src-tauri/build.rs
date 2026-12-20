//! Embeds the Tauri configuration, icons and capabilities into the binary.

fn main() {
    // The built interface goes into the program, and Cargo would not notice a new one.
    println!("cargo::rerun-if-changed=../dist");
    tauri_build::build();
}
