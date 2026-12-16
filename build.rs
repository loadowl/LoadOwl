use std::{env, fs, path::PathBuf, process::Command};

// A plain Rust shell often has the SDK installed without its tools on PATH.
fn resource_compiler() -> PathBuf {
    if let Some(rc) = env::var_os("RC") {
        return rc.into();
    }
    if let Some(rc) = env::var_os("PATH").and_then(|path| {
        env::split_paths(&path)
            .map(|dir| dir.join("rc.exe"))
            .find(|rc| rc.is_file())
    }) {
        return rc;
    }
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").expect("Windows SDK required"))
        .join(r"Windows Kits\10\bin");
    fs::read_dir(kits)
        .expect("Install the Windows SDK or set RC to rc.exe")
        .flatten()
        .map(|entry| entry.path().join(r"x64\rc.exe"))
        .filter(|rc| rc.is_file())
        .max()
        .expect("Set RC to the Windows SDK resource compiler")
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rerun-if-env-changed=RC");
        println!("cargo:rerun-if-changed=assets/loadowl.rc");
        println!("cargo:rerun-if-changed=assets/brand/loadowl.ico");
        let res = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("loadowl.res");
        let status = Command::new(resource_compiler())
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg("assets/loadowl.rc")
            .status()
            .expect("Run the Windows SDK resource compiler");
        assert!(status.success(), "Failed to compile the LoadOwl icon");
        println!("cargo:rustc-link-arg={}", res.display());

        // Use native themed buttons and the double-buffered report view.
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'");
    }
}
