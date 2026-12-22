//! Windows only: put the app icon, version information and an application manifest
//! into ad-atomos.exe, so Explorer, the Start menu, a pinned taskbar button and the
//! file's Properties all show Ad Atomos properly. (The running window gets the same
//! icon at start-up, see app::icon.)

fn main() {
    println!("cargo:rerun-if-changed=packaging/windows/ad-atomos.ico");
    println!("cargo:rerun-if-changed=packaging/windows/ad-atomos.manifest");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/windows/ad-atomos.ico");
        res.set("ProductName", "Ad Atomos");
        res.set("FileDescription", "Ad Atomos");
        res.set("CompanyName", "PyMite6941");
        res.set("LegalCopyright", "Copyright © 2026 PyMite6941");
        res.set("OriginalFilename", "ad-atomos.exe");
        res.set("InternalName", "ad-atomos");
        match std::fs::read_to_string("packaging/windows/ad-atomos.manifest") {
            Ok(manifest) => {
                res.set_manifest(&manifest);
            }
            Err(e) => println!("cargo:warning=no application manifest: {e}"),
        }
        if let Err(e) = res.compile() {
            // A missing resource compiler must not stop the build; the app just
            // has the generic icon in Explorer (the window icon still works).
            println!("cargo:warning=could not embed the Windows resources: {e}");
        }
    }
}
