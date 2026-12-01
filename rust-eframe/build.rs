fn main() {
    println!("cargo:rerun-if-changed=app.manifest");

    #[cfg(target_os = "windows")]
    {
        // Embeds authentic VS_VERSION_INFO and asInvoker manifest into ngx-inspector.exe.
        // Unsigned Rust binaries without PE version metadata and explicit user-level manifests
        // frequently trigger Windows Defender ML false positives (e.g. Wacatac heuristics).
        let mut res = winresource::WindowsResource::new();
        res.set_manifest_file("app.manifest");
        res.set("ProductName", "ngx-inspector");
        res.set("FileDescription", "ngx-inspector — NVIDIA Profile Inspector & NGX Utility");
        res.set("CompanyName", "ARS-Nova401 Open Source");
        res.set("LegalCopyright", "Copyright (c) 2026 ARS-Nova401 (MIT License)");
        res.set("OriginalFilename", "ngx-inspector.exe");
        res.set("InternalName", "ngx-inspector");
        let _ = res.compile();
    }
}
