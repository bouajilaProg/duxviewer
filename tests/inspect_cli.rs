use serde_json::{Value, json};
use std::{
    ffi::OsStr,
    fs,
    path::Path,
    process::{Command, Output},
};

fn inspect(directory: &Path, arguments: &[&OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_duxviewer"))
        .arg("--inspect")
        .args(arguments)
        .current_dir(directory)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("XDG_STATE_HOME", directory.join("state"))
        .env("XDG_DATA_HOME", directory.join("data"))
        .env("XDG_CONFIG_HOME", directory.join("config"))
        .env("XDG_CACHE_HOME", directory.join("cache"))
        .env("APPDATA", directory.join("config"))
        .env("LOCALAPPDATA", directory.join("data"))
        .output()
        .expect("run the DuxViewer binary")
}

fn inspect_file(path: &Path) -> Value {
    let directory = path.parent().unwrap();
    let before = fs::read(path).unwrap();
    let output = inspect(directory, &[path.as_os_str()]);
    assert!(
        output.status.success(),
        "{}: {}",
        path.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(path).unwrap(), before);
    serde_json::from_slice(&output.stdout).expect("parse inspection JSON")
}

fn copy_fixture(directory: &Path, name: &str) -> std::path::PathBuf {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let destination = directory.join(name);
    fs::copy(fixture, &destination).unwrap();
    destination
}

fn assert_paged(summary: &Value, format: &str) {
    assert_eq!(summary["format"], format);
    assert_eq!(summary["pages"], 2);
    assert_eq!(summary["sheets"], json!([]));
    assert_eq!(summary["first_page_pixels"][0], 720);
    assert!(summary["first_page_pixels"][1].as_u64().unwrap() > 0);
}

#[test]
fn inspect_word_reports_rendered_pages() {
    let directory = tempfile::tempdir().unwrap();
    let path = copy_fixture(directory.path(), "sample.docx");
    assert_paged(&inspect_file(&path), "Word");
}

#[test]
fn inspect_spreadsheets_reports_sheet_dimensions() {
    let directory = tempfile::tempdir().unwrap();
    let excel = inspect_file(&copy_fixture(directory.path(), "sample.xlsx"));
    assert_eq!(excel["format"], "Excel");
    assert_eq!(
        excel["sheets"],
        json!([
            {"name": "Data", "rows": 5, "columns": 3},
            {"name": "Empty", "rows": 0, "columns": 0}
        ])
    );
    let csv = inspect_file(&copy_fixture(directory.path(), "sample.csv"));
    assert_eq!(csv["format"], "Csv");
    assert_eq!(csv["pages"], 0);
    assert!(csv["first_page_pixels"].is_null());
    assert_eq!(csv["sheets"][0]["rows"], 4);
    assert_eq!(csv["sheets"][0]["columns"], 3);
}

#[test]
fn inspect_text_reports_utf8_byte_counts() {
    let directory = tempfile::tempdir().unwrap();
    let text = "# Duck 🦆\n";
    for (name, format) in [("notes.md", "Markdown"), ("notes.txt", "PlainText")] {
        let path = directory.path().join(name);
        fs::write(&path, text).unwrap();
        let summary = inspect_file(&path);
        assert_eq!(summary["format"], format);
        assert_eq!(summary["text_bytes"], text.len());
    }
}

#[test]
fn inspect_invalid_invocations_fail_with_diagnostics() {
    let directory = tempfile::tempdir().unwrap();
    let cases: [(&[&OsStr], &str); 2] = [
        (&[], "Usage: duxviewer --inspect FILE"),
        (
            &[OsStr::new("one.txt"), OsStr::new("two.txt")],
            "Usage: duxviewer --inspect FILE",
        ),
    ];
    for (arguments, diagnostic) in cases {
        let output = inspect(directory.path(), arguments);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(diagnostic), "{stderr}");
    }

    let missing = inspect(directory.path(), &[OsStr::new("missing.pdf")]);
    assert!(!missing.status.success());
    assert!(missing.stdout.is_empty());
    assert!(!missing.stderr.is_empty());
}

#[test]
fn inspect_unknown_extensions_uses_the_available_preview() {
    let directory = tempfile::tempdir().unwrap();
    let plain = directory.path().join("notes.unknown");
    let binary = directory.path().join("bytes.unknown");
    fs::write(&plain, "Local text\n").unwrap();
    fs::write(&binary, b"header\0\xff").unwrap();
    assert_eq!(inspect_file(&plain)["format"], "PlainText");
    assert_eq!(inspect_file(&binary)["format"], "Binary");
}

#[test]
#[ignore = "requires bundled PDFium"]
fn inspect_pdf_reports_rendered_pages() {
    let directory = tempfile::tempdir().unwrap();
    let path = copy_fixture(directory.path(), "sample.pdf");
    assert_paged(&inspect_file(&path), "Pdf");
}
