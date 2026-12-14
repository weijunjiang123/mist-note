fn main() {
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("windows") => {
            println!("cargo:rerun-if-changed=native/windows.c");
            cc::Build::new()
                .file("native/windows.c")
                .flag_if_supported("/utf-8")
                .compile("mist_tray");
            println!("cargo:rustc-link-lib=shell32");
            println!("cargo:rustc-link-lib=user32");
            println!("cargo:rustc-link-lib=gdi32");
        }
        Ok("macos") => {
            println!("cargo:rerun-if-changed=native/macos.m");
            cc::Build::new()
                .file("native/macos.m")
                .flag("-fobjc-arc")
                .compile("mist_tray");
            println!("cargo:rustc-link-lib=framework=AppKit");
        }
        _ => {}
    }
}
