fn main() {
    println!("cargo:rerun-if-changed=axwake.swift");
    println!("cargo:rerun-if-changed=displays.swift");
    println!("cargo:rerun-if-changed=scroll.swift");
    println!("cargo:rerun-if-changed=media.swift");
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=dock.swift");
        let dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        // Render at build time so the executable needs no loose image files.
        let status = std::process::Command::new("swift")
            .arg("dock.swift")
            .arg(dir.join("Dock.png"))
            .status()
            .expect("swift dock.swift");
        assert!(status.success(), "failed to render the macOS Dock icon");

        for (src, name, env) in [
            ("axwake.swift", "axwake", "SNAPWISE_AXWAKE"),
            ("displays.swift", "displays", "SNAPWISE_DISPLAYS"),
            ("scroll.swift", "scroll", "SNAPWISE_SCROLL"),
            ("media.swift", "media", "SNAPWISE_MEDIA"),
        ] {
            let out = dir.join(name);
            let status = std::process::Command::new("swiftc")
                .args(["-O", "-o"])
                .arg(&out)
                .arg(src)
                .status()
                .expect("swiftc");
            assert!(status.success(), "{src} failed to compile");
            println!("cargo:rustc-env={env}={}", out.display());
        }
    }
}
