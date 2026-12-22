//! Gibt Clawd.exe ihr Symbol und die Angaben, die Windows unter Eigenschaften und im Task-Manager zeigt.
//! Das geht nur beim Bauen auf Windows; überall sonst (auch beim Prüfen für Windows) passiert hier nichts.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=assets/clawd.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut exe = winresource::WindowsResource::new();
        exe.set_icon("assets/clawd.ico");
        exe.set("ProductName", "Clawd");
        exe.set("FileDescription", "Clawd"); // so heißt er im Task-Manager
        exe.set("OriginalFilename", "Clawd.exe");
        exe.set("LegalCopyright", "© 2026 MySquat516, MIT-Lizenz");
        exe.set_language(0x0407); // Deutsch
        exe.compile().expect("Symbol und Angaben für Clawd.exe");
    }
}
