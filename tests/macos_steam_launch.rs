#![cfg(target_os = "macos")]

use std::process::Command;

#[test]
fn launches_the_target_with_only_its_arguments() {
    let result = Command::new(env!("CARGO_BIN_EXE_remoteplayforever"))
        .args([
            "--steam-launch-target",
            "/usr/bin/printf",
            "--args",
            "%s",
            "argument with spaces",
            "--",
            "/original Steam game.app",
            "--original-option",
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"argument with spaces");
}

#[test]
fn preserves_the_game_exit_status() {
    let status = Command::new(env!("CARGO_BIN_EXE_remoteplayforever"))
        .args(["--steam-launch-target", "/usr/bin/false", "--", "original"])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}
