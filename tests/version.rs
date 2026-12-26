use std::process::Command;

#[test]
fn cli_version_prints_release_line_and_codename() {
    let output = Command::new(env!("CARGO_BIN_EXE_folio-fold"))
        .arg("--version")
        .output()
        .expect("run folio-fold --version");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.trim(), folio_fold::version::version_line());
    assert_eq!(
        stdout.trim(),
        format!("FolioFold v{} \"Cyclops\"", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn cli_short_version_flag_also_works() {
    let output = Command::new(env!("CARGO_BIN_EXE_folio-fold"))
        .arg("-V")
        .output()
        .expect("run folio-fold -V");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        folio_fold::version::version_line()
    );
}
