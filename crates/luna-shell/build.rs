fn main() {
    println!("cargo:rerun-if-changed=shim/luna_shell.m");
    // The open-documents shim is macOS only.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("shim/luna_shell.m")
            .flag("-fobjc-arc")
            .compile("luna_shell");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=CoreServices");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
}
