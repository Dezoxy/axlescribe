use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const COMPLETE: &str = "tests/fixtures/sim-autoscan.txt";
const INTERRUPTED: &str = "tests/fixtures/sim-interrupted.txt";

struct Preview {
    root: PathBuf,
    destination: PathBuf,
}

impl Preview {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let root = std::env::temp_dir().join(format!(
                "axlescribe-preview-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&root) {
                Ok(()) => {
                    let destination = root.join("workshop report.html");
                    return Self { root, destination };
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("{}: {error}", root.display()),
            }
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_axlescribe"));
        command
            .arg("preview")
            .env("XDG_CONFIG_HOME", self.root.join("xdg"))
            .env("HOME", self.root.join("home"));
        command
    }

    fn config(&self, relative_dir: &str, data: &str) {
        let directory = self.root.join(relative_dir).join("axlescribe");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("workshop.json"), data).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command()
            .args(args)
            .arg("--output")
            .arg(&self.destination)
            .output()
            .unwrap()
    }

    fn html(&self, output: Output, code: i32) -> String {
        assert_exit(&output, code);
        assert!(output.stderr.is_empty());
        fs::read_to_string(&self.destination).unwrap()
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn assert_exit(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn preview_without_configuration_is_self_contained_and_keeps_fault_read_states() {
    let preview = Preview::new();
    let html = preview.html(preview.run(&[COMPLETE]), 0);
    assert!(html.starts_with("<!doctype html>"));
    for evidence in [
        "Workshop report",
        "Source: VCDS Auto-Scan (saved file)",
        "01234 SIM temperature signal",
        "Faults: unread",
        "Faults: none reported",
        "@media print",
        "default-src 'none'",
    ] {
        assert!(html.contains(evidence), "{evidence}");
    }
    for external in [
        "<link", "<script", "<img", "<iframe", "http://", "https://", "@import",
    ] {
        assert!(!html.contains(external), "{external}");
    }
}

#[test]
fn preview_uses_xdg_before_home_and_escapes_the_name() {
    let preview = Preview::new();
    preview.config("home/.config", r#"{"name":"Example Workshop"}"#);
    preview.config("xdg", r#"{"name":"<script> & \"East\""}"#);
    let html = preview.html(preview.run(&[COMPLETE]), 0);
    assert!(html.contains("&lt;script&gt; &amp; &quot;East&quot;"));
    assert!(!html.contains("<script"));
    assert!(!html.contains("Example Workshop"));

    fs::remove_file(&preview.destination).unwrap();
    fs::copy(COMPLETE, preview.root.join("-scan.txt")).unwrap();
    let output = preview
        .command()
        .env_remove("XDG_CONFIG_HOME")
        .current_dir(&preview.root)
        .arg("--output")
        .arg(&preview.destination)
        .arg("--")
        .arg("-scan.txt")
        .output()
        .unwrap();
    assert!(preview.html(output, 0).contains("Example Workshop"));
}

#[test]
fn no_branding_bypasses_invalid_config_and_omits_a_valid_name() {
    let preview = Preview::new();
    let original = preview.html(preview.run(&[COMPLETE]), 0);
    fs::remove_file(&preview.destination).unwrap();

    preview.config("xdg", r#"{"name":"Example Workshop"}"#);
    let html = preview.html(preview.run(&["--no-branding", COMPLETE]), 0);
    assert_eq!(html, original);
    fs::remove_file(&preview.destination).unwrap();

    preview.config("xdg", "{bad json");
    let error = preview.run(&[COMPLETE]);
    assert_exit(&error, 1);
    assert!(String::from_utf8_lossy(&error.stderr).contains("workshop.json"));
    assert!(!preview.destination.exists());
    let html = preview.html(preview.run(&[COMPLETE, "--no-branding"]), 0);
    assert_eq!(html, original);
}

#[test]
fn interrupted_preview_is_saved_with_status_one() {
    let preview = Preview::new();
    let html = preview.html(preview.run(&[INTERRUPTED]), 1);
    for evidence in [
        "Source: VCDS Auto-Scan (saved file)",
        "Report: incomplete",
        "Gateway discovery failed",
        "No controller observations",
    ] {
        assert!(html.contains(evidence), "{evidence}");
    }
}

#[test]
fn preview_rejects_usage_and_input_errors_and_does_not_replace_a_report() {
    let preview = Preview::new();
    let missing_output = preview.command().arg(COMPLETE).output().unwrap();
    assert_exit(&missing_output, 2);
    assert!(String::from_utf8_lossy(&missing_output.stderr).contains("Usage"));

    for (args, code) in [
        (&[COMPLETE, "--json"][..], 2),
        (&[COMPLETE, COMPLETE], 2),
        (&["Cargo.toml"], 1),
    ] {
        let output = preview.run(args);
        assert_exit(&output, code);
        assert!(!output.stderr.is_empty());
        assert!(!preview.destination.exists());
    }

    fs::write(&preview.destination, "keep this report").unwrap();
    let output = preview.run(&[COMPLETE]);
    assert_exit(&output, 1);
    assert!(!output.stderr.is_empty());
    assert_eq!(
        fs::read_to_string(&preview.destination).unwrap(),
        "keep this report"
    );
}
