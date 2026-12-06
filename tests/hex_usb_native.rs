#![cfg(target_os = "macos")]

use std::{fs, path::Path, process::Command};

#[test]
fn successful_lookup_with_null_iterator_means_no_device() {
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/native/hex_usb_empty_match.c"
    );
    let executable =
        Path::new(env!("OUT_DIR")).join(format!("hex_usb_empty_match-{}", std::process::id()));
    let build = Command::new("xcrun")
        .args([
            "--sdk",
            "macosx",
            "clang",
            "-std=c17",
            "-Wall",
            "-Wextra",
            "-Werror",
            source,
            "-framework",
            "CoreFoundation",
            "-o",
        ])
        .arg(&executable)
        .output()
        .expect("compile the native USB regression");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );

    let test = Command::new(&executable).output();
    fs::remove_file(executable).expect("remove the native USB regression executable");
    let test = test.expect("run the native USB regression");
    assert!(
        test.status.success(),
        "{}",
        String::from_utf8_lossy(&test.stderr)
    );
}
