//! Desktop integration shared by the standalone app and the Steam plugin helper.
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(home);
    #[cfg(target_os = "macos")]
    let base = home().join("Library/Application Support");
    #[cfg(target_os = "linux")]
    let base = xdg_dir("XDG_CONFIG_HOME", ".config");
    base.join("RemotePlayForever")
}

pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(home);
    #[cfg(target_os = "macos")]
    let base = home().join("Library/Application Support");
    #[cfg(target_os = "linux")]
    let base = xdg_dir("XDG_DATA_HOME", ".local/share");
    base.join("RemotePlayForever")
}

#[cfg(target_os = "linux")]
fn xdg_dir(key: &str, fallback: &str) -> PathBuf {
    std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(fallback))
}

pub fn desktop_dir() -> PathBuf {
    home().join("Desktop")
}

/// Resolve bundles without `open -a`: the actual game must inherit Steam's overlay environment,
/// and the launcher must be able to wait for its process to exit.
pub fn executable_path(path: &Path) -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    if path.is_dir() && path.extension().is_some_and(|e| e == "app") {
        let info = plist::Value::from_file(path.join("Contents/Info.plist"))
            .context("Could not read the application's Info.plist")?;
        let name = info
            .as_dictionary()
            .and_then(|d| d.get("CFBundleExecutable"))
            .and_then(plist::Value::as_string)
            .context("Application has no CFBundleExecutable")?;
        anyhow::ensure!(
            !name.is_empty() && !name.contains('/') && name != "." && name != "..",
            "Invalid CFBundleExecutable"
        );
        return Ok(path.join("Contents/MacOS").join(name));
    }
    Ok(path.to_owned())
}

/// Match the name on ReplayKit's system prompt to the app the host selected.
#[cfg(target_os = "macos")]
pub fn capture_consent_hint(target: &Path) -> Option<String> {
    let bundle = target
        .ancestors()
        .find(|p| p.extension().is_some_and(|ext| ext == "app"))?;
    let info = plist::Value::from_file(bundle.join("Contents/Info.plist")).ok()?;
    let id = info
        .as_dictionary()?
        .get("CFBundleIdentifier")?
        .as_string()?;
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
    {
        return None;
    }
    let name = bundle.file_stem()?.to_str()?;
    Some(format!(
        "{} {name} ({id}). {}",
        crate::i18n::tr("Sharing", "Udostępnianie gry"),
        crate::i18n::tr(
            "macOS may show this identifier with a process number when asking to capture the game. Keep the game open when inviting another guest.",
            "macOS może wyświetlić ten identyfikator z numerem procesu, pytając o zgodę na przechwytywanie gry. Zapraszając kolejnego gościa, pozostaw grę otwartą."
        )
    ))
}

pub fn is_game_path(path: &Path) -> bool {
    #[cfg(windows)]
    return path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        executable_path(path)
            .ok()
            .and_then(|p| p.metadata().ok())
            .is_some_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            && !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    }
}

pub fn pick_game() -> Option<PathBuf> {
    let dialog = rfd::FileDialog::new().set_title(crate::i18n::tr(
        "Pick the game executable",
        "Wybierz plik wykonywalny gry",
    ));
    #[cfg(windows)]
    let dialog = dialog.add_filter("Executables (*.exe)", &["exe"]);
    dialog.pick_file()
}

pub fn open_path(path: impl AsRef<std::ffi::OsStr>) -> Result<()> {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(path)
        .spawn()
        .context("Could not open the desktop link")?;
    Ok(())
}

#[cfg(unix)]
pub fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "macos")]
    #[test]
    fn resolves_binary_bundle_plist_and_rejects_traversal() {
        let root = std::env::temp_dir().join(format!("rpf-bundle-{}.app", std::process::id()));
        std::fs::create_dir_all(root.join("Contents/MacOS")).unwrap();
        let mut fields = plist::Dictionary::new();
        fields.insert(
            "CFBundleExecutable".into(),
            plist::Value::String("Game With Spaces".into()),
        );
        fields.insert(
            "CFBundleIdentifier".into(),
            plist::Value::String("org.example.Game".into()),
        );
        plist::Value::Dictionary(fields.clone())
            .to_file_binary(root.join("Contents/Info.plist"))
            .unwrap();
        assert_eq!(
            super::executable_path(&root).unwrap(),
            root.join("Contents/MacOS/Game With Spaces")
        );
        let hint = super::capture_consent_hint(&root).unwrap();
        assert!(hint.contains("org.example.Game"));
        assert_eq!(
            super::capture_consent_hint(&super::executable_path(&root).unwrap()),
            Some(hint)
        );
        fields.insert(
            "CFBundleExecutable".into(),
            plist::Value::String("../../unexpected".into()),
        );
        plist::Value::Dictionary(fields)
            .to_file_xml(root.join("Contents/Info.plist"))
            .unwrap();
        assert!(super::executable_path(&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn shell_paths_are_literal_even_with_apostrophes() {
        assert_eq!(super::shell_quote("a'b $HOME;`id`"), "'a'\\''b $HOME;`id`'");
    }
    #[cfg(unix)]
    #[test]
    fn unix_game_needs_execute_permission() {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::temp_dir().join(format!("rpf-executable-{}", std::process::id()));
        std::fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(!super::is_game_path(&path));
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(super::is_game_path(&path));
        std::fs::remove_file(path).unwrap();
    }
}
