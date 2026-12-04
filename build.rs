//! Embed the Windows icon, version info and application manifest.
//!
//! On other platforms this is a no-op, so the same source tree builds
//! unchanged on Linux and macOS.

fn main() {
    println!("cargo:rerun-if-changed=packaging/windows/focus-mode.ico");
    println!("cargo:rerun-if-changed=packaging/windows/focus-mode.manifest");

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("packaging/windows/focus-mode.ico");
        res.set_manifest_file("packaging/windows/focus-mode.manifest");
        res.set("ProductName", "Focus Mode");
        res.set("FileDescription", "Focus Mode - distraction blocker");
        res.set("CompanyName", "Dmitriy Grebenev");
        res.set("LegalCopyright", "MIT License");
        res.set("OriginalFilename", "focus-mode.exe");

        // Never fail the build because a resource compiler is unavailable;
        // the app still works, it just lacks the Explorer icon/version info.
        if let Err(err) = res.compile() {
            println!("cargo:warning=Windows resources were not embedded: {err}");
        }
    }
}
