// The Windows exe gets the app symbol and version details (Explorer, taskbar, "Apps & features",
// Authenticode signing services such as SignPath require the version resource). Other targets skip it.
fn main() {
    println!("cargo:rerun-if-changed=assets/noforgetti.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/noforgetti.ico")
            .set("ProductName", "Noforgetti")
            .set("FileDescription", "Noforgetti")
            .set("OriginalFilename", "noforgetti.exe")
            .set("LegalCopyright", "© 2026 Noforgetti");
        // DLLs come from System32 only: the app is started from the downloads folder, where anything may lie beside it.
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        }
        res.compile().expect("the Windows resource (icon, version) could not be compiled");
    }
}
