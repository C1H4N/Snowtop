//! Embeds the app icon and version information in Snowtop.exe
//! (shown in Explorer, Task Manager and the file's Properties).

fn main() {
    println!("cargo:rerun-if-changed=assets/snowtop.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/snowtop.ico")
        .set("FileDescription", "Snowtop")
        .set("ProductName", "Snowtop")
        .set("OriginalFilename", "Snowtop.exe")
        .set("LegalCopyright", "Copyright 2026 C1H4N and the Snowtop contributors. Apache License 2.0.")
        .set("CompanyName", "Snowtop contributors");
    if let Err(e) = res.compile() {
        // a missing Windows SDK (rc.exe) only costs the icon, not the build
        println!("cargo:warning=could not embed the icon and version info: {e}");
    }
}
