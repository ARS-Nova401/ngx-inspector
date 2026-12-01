fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/ngx-inspector.ico");

    // Check target OS (not host OS) so PE manifest & VS_VERSION_INFO embed on both
    // native Windows MSVC builds and Linux -> Windows x64 cross-compilations.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        let mut res = winresource::WindowsResource::new();
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
            && cfg!(not(target_os = "windows"))
        {
            res.set_windres_path("x86_64-w64-mingw32-windres");
        }
        res.set_manifest_file("app.manifest");
        res.set_icon("assets/ngx-inspector.ico");
        res.set("ProductName", "ngx-inspector");
        res.set(
            "FileDescription",
            "ngx-inspector — NVIDIA Profile Inspector, Smooth Motion & NGX Utility",
        );
        res.set("CompanyName", "ARS-Nova401 Open Source");
        res.set(
            "LegalCopyright",
            "Copyright (c) 2026 ARS-Nova401 (MIT License)",
        );
        res.set("OriginalFilename", "ngx-inspector.exe");
        res.set("InternalName", "ngx-inspector");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource metadata embedding skipped: {err}");
        }
    }
}
