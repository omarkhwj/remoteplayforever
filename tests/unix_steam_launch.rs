#![cfg(unix)]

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

#[test]
fn keeps_steam_environment_and_uses_the_target_directory() {
    let result = Command::new(env!("CARGO_BIN_EXE_remoteplayforever"))
        .env("SteamAppId", "12345")
        .env_remove("SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD")
        .args([
            "--steam-launch-target",
            "/bin/sh",
            "--args=-c",
            "--args",
            r#"printf '%s %s %s' "$SteamAppId" "$PWD" "$SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD""#,
            "--",
            "original",
            "--help",
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result.stderr);
    let directory = std::fs::canonicalize("/bin/sh").unwrap();
    let expected = format!("12345 {} 1", directory.parent().unwrap().display());
    assert_eq!(result.stdout, expected.as_bytes());
}

#[test]
fn missing_target_fails_instead_of_starting_the_ui_or_original_command() {
    let result = Command::new(env!("CARGO_BIN_EXE_remoteplayforever"))
        .args([
            "--steam-launch-target",
            "/missing/rpf-target",
            "--",
            "/usr/bin/true",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("/missing/rpf-target"));
}
