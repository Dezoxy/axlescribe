use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=native/hex_usb.c");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }

    println!("cargo:rerun-if-env-changed=DEVELOPER_DIR");
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");

    let target = env::var("CARGO_CFG_TARGET_ARCH").expect("Cargo target architecture");
    let arch = match target.as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => panic!("unsupported macOS architecture: {target}"),
    };
    let rustc = env::var_os("RUSTC").expect("Cargo Rust compiler");
    let triple = env::var_os("TARGET").expect("Cargo target triple");
    let deployment = Command::new(rustc)
        .args(["--print", "deployment-target", "--target"])
        .arg(triple)
        .output()
        .expect("query the macOS deployment target");
    assert!(
        deployment.status.success(),
        "query the macOS deployment target"
    );
    let deployment = std::str::from_utf8(&deployment.stdout)
        .expect("decode the macOS deployment target")
        .trim()
        .strip_prefix("MACOSX_DEPLOYMENT_TARGET=")
        .expect("parse the macOS deployment target");

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let object = out_dir.join("hex_usb.o");
    let library = out_dir.join("libaxlescribe_hex_usb.a");

    let mut clang = Command::new("xcrun");
    clang
        .env("MACOSX_DEPLOYMENT_TARGET", deployment)
        .args(["--sdk", "macosx", "clang", "-arch", arch])
        .args(["-std=c17", "-Wall", "-Wextra", "-Werror"])
        .args(["-c", "native/hex_usb.c", "-o"])
        .arg(&object);
    run(&mut clang, "compile the macOS USB descriptor helper");

    run(
        Command::new("xcrun")
            .args(["--sdk", "macosx", "libtool", "-static", "-o"])
            .arg(&library)
            .arg(&object),
        "archive the macOS USB descriptor helper",
    );

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=axlescribe_hex_usb");
    println!("cargo:rustc-link-lib=framework=CoreFoundation");
    println!("cargo:rustc-link-lib=framework=IOKit");
}

fn run(command: &mut Command, operation: &str) {
    let status = command
        .status()
        .unwrap_or_else(|error| panic!("failed to {operation}: {error}"));
    assert!(status.success(), "failed to {operation}: {status}");
}
