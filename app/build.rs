fn main() {
    println!("cargo:rerun-if-changed=axwake.swift");
    println!("cargo:rerun-if-changed=displays.swift");
    println!("cargo:rerun-if-changed=media.swift");
    println!("cargo:rerun-if-changed=stream.swift");
    println!("cargo:rerun-if-changed=windows.swift");
    println!("cargo:rerun-if-changed=picker.swift");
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
            ("axwake.swift", "axwake", "SNAPO_AXWAKE"),
            ("displays.swift", "displays", "SNAPO_DISPLAYS"),
            ("media.swift", "media", "SNAPO_MEDIA"),
            ("stream.swift", "stream", "SNAPO_STREAM"),
            ("windows.swift", "windows", "SNAPO_WINDOWS"),
        ] {
            let out = dir.join(name);
            let mut cmd = std::process::Command::new("swiftc");
            cmd.args(["-O", "-o"]).arg(&out).arg(src);
            if src == "stream.swift" {
                cmd.args([
                    "-framework", "ScreenCaptureKit",
                    "-framework", "CoreMedia",
                    "-framework", "CoreVideo",
                    "-framework", "CoreGraphics",
                ]);
            }
            let status = cmd.status().expect("swiftc");
            assert!(status.success(), "{src} failed to compile");
            println!("cargo:rustc-env={env}={}", out.display());
        }

        // Loaded into Snapo so the system window picker uses this app's screen recording permission.
        let picker = dir.join("libsnapopicker.dylib");
        let status = std::process::Command::new("swiftc")
            .args(["-swift-version", "5", "-O", "-emit-library", "-module-name", "SnapoPicker", "-o"])
            .arg(&picker)
            .arg("picker.swift")
            .args([
                "-framework", "ScreenCaptureKit",
                "-framework", "AppKit",
                "-framework", "CoreGraphics",
                "-framework", "ImageIO",
                "-framework", "UniformTypeIdentifiers",
            ])
            .status()
            .expect("swiftc picker.swift");
        assert!(status.success(), "picker.swift failed to compile");
        println!("cargo:rustc-link-search=native={}", dir.display());
        println!("cargo:rustc-link-lib=dylib=snapopicker");
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", dir.display());
    }
}
