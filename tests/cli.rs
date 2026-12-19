// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::process::Command;

#[test]
fn help_lists_commands_and_succeeds() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-debian-run");

    // Act
    let out = Command::new(bin).arg("--help").output().expect("spawn bin");

    // Assert
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("sigmaos-debian-run"), "stdout={stdout}");
    assert!(stdout.contains("trixie"), "stdout={stdout}");
}

#[test]
fn desktop_generates_valid_desktop_entry() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-debian-run");

    // Act
    let out = Command::new(bin)
        .args([
            "desktop",
            "SigmaEditor",
            "/var/lib/sigmaos/chroots/trixie",
            "/usr/bin/editor",
            "--icon",
            "accessories-text-editor",
        ])
        .output()
        .expect("spawn bin");

    // Assert
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("[Desktop Entry]"), "stdout={stdout}");
    assert!(stdout.contains("Name=SigmaEditor"), "stdout={stdout}");
    assert!(
        stdout.contains("Icon=accessories-text-editor"),
        "stdout={stdout}"
    );
}

#[test]
fn unknown_command_and_missing_flags_exit_2() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-debian-run");

    // Act
    let unknown = Command::new(bin).arg("bogus").output().expect("spawn bin");
    let no_path = Command::new(bin)
        .args(["create", "--suite", "trixie"])
        .output()
        .expect("spawn bin");

    // Assert
    assert_eq!(unknown.status.code(), Some(2));
    assert_eq!(no_path.status.code(), Some(2));
}
