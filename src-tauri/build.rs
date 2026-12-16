fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" {
        std::env::set_var("MACOSX_DEPLOYMENT_TARGET", "13.4");
        cc::Build::new()
            .file("macos/onekit_mac.m")
            .flag("-fobjc-arc")
            .flag("-Wno-deprecated-declarations")
            .compile("onekit_mac");
        for framework in [
            "AppKit",
            "ApplicationServices",
            "Carbon",
            "CoreFoundation",
            "CoreGraphics",
            "Foundation",
            "Vision",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        println!("cargo:rerun-if-changed=macos/onekit_mac.m");
        println!("cargo:rustc-link-arg=-mmacosx-version-min=13.4");
    }
    tauri_build::build();
}
