fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=app.rc");
        println!("cargo:rerun-if-changed=icons/icon.ico");
        let _ = embed_resource::compile("app.rc", embed_resource::NONE);
    }

    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=macos/perepet_macos.m");
        cc::Build::new()
            .file("macos/perepet_macos.m")
            .flag("-fobjc-arc")
            .flag("-Wno-deprecated-declarations")
            .compile("perepet_macos");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=CoreGraphics");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
}
