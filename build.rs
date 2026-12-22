//! Windows only: put the app icon and version info into ad-atomos.exe, so
//! Explorer, the Start menu and a pinned taskbar button show the Ad Atomos icon.
//! (The running window gets the same icon at start-up, see app::icon.)

fn main() {
    println!("cargo:rerun-if-changed=packaging/windows/ad-atomos.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/windows/ad-atomos.ico");
        res.set("ProductName", "Ad Atomos");
        res.set("FileDescription", "Ad Atomos");
        if let Err(e) = res.compile() {
            // A missing resource compiler must not stop the build; the app just
            // has the generic icon in Explorer (the window icon still works).
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
}
