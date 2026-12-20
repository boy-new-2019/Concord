use std::{env, path::PathBuf, process::Command};
fn main() {
    for p in [
        "assets/concord.ico",
        "assets/concord.rc",
        "assets/concord.manifest",
    ] {
        println!("cargo:rerun-if-changed={p}")
    }
    let target = env::var("TARGET").unwrap();
    assert_eq!(
        target, "x86_64-pc-windows-gnu",
        "Use the Windows GNU toolchain"
    );
    let dest = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("concord.o");
    let status = Command::new("windres")
        .current_dir("assets")
        .args([
            "--preprocessor=cmd",
            "--preprocessor-arg=/d",
            "--preprocessor-arg=/c",
            "--preprocessor-arg=type",
            "-i",
            "concord.rc",
            "-O",
            "coff",
            "-o",
        ])
        .arg(&dest)
        .status()
        .expect("MinGW-w64 windres");
    assert!(status.success(), "Failed to embed Windows resources");
    println!("cargo:rustc-link-arg={}", dest.display());
}
