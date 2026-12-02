fn main() {
    // Debug builds (and so `cargo test`) keep the element names and types the
    // UI tests of step B2 search by; the release build leaves them out.
    let debug = std::env::var("PROFILE").as_deref() != Ok("release");
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into()).with_debug_info(debug);
    slint_build::compile_with_config("ui/app.slint", config).expect("the UI compiles");

    // Icon, version and manifest of DTS2TrueHD.exe.
    println!("cargo:rerun-if-changed=windows/app.ico");
    println!("cargo:rerun-if-changed=windows/app.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("windows/app.ico")
            .set_manifest_file("windows/app.manifest")
            .set("ProductName", "DTS2TrueHD")
            .set("FileDescription", "DTS2TrueHD")
            .set("OriginalFilename", "DTS2TrueHD.exe");
        res.compile().expect("the Windows resources compile");
    }
}
