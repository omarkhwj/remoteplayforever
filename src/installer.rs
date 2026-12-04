use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

use crate::i18n::tr;

/// Create a desktop shortcut (.bat) that launches `game_path` with a Remote Play Together session.
pub fn create_desktop_shortcut(game_name: &str, game_path: &Path) -> Result<PathBuf> {
    let current_exe = std::env::current_exe()?;
    let desktop = crate::platform::desktop_dir();
    anyhow::ensure!(
        desktop.is_dir(),
        "Desktop folder does not exist: {}",
        desktop.display()
    );
    let shortcut_file = desktop.join(shortcut_file_name(game_name));

    std::fs::write(&shortcut_file, shortcut_script(&current_exe, game_path)).with_context(
        || {
            format!(
                "{}: {}",
                tr(
                    "Could not write the shortcut",
                    "Nie udało się zapisać skrótu"
                ),
                shortcut_file.display()
            )
        },
    )?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&shortcut_file, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(shortcut_file)
}

/// File name for the shortcut; characters Windows does not allow in names are dropped.
fn shortcut_file_name(game_name: &str) -> String {
    let clean: String = game_name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let extension = if cfg!(windows) {
        "bat"
    } else if cfg!(target_os = "macos") {
        "command"
    } else {
        "sh"
    };
    format!("{} (Remote Play).{extension}", clean.trim())
}

#[cfg(windows)]
fn shortcut_script(app_exe: &Path, game_path: &Path) -> String {
    format!(
        "@echo off\r\nstart \"\" \"{}\" --run \"{}\"\r\n",
        app_exe.display(),
        game_path.display()
    )
}

#[cfg(unix)]
fn shortcut_script(app_exe: &Path, game_path: &Path) -> String {
    format!(
        "#!/bin/sh\nexec {} --run {}\n",
        crate::platform::shell_quote(&app_exe.to_string_lossy()),
        crate::platform::shell_quote(&game_path.to_string_lossy())
    )
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn shortcut_name_drops_characters_windows_rejects() {
        assert_eq!(
            shortcut_file_name("LEGO: Marvel? 2"),
            "LEGO Marvel 2 (Remote Play).bat"
        );
        assert_eq!(shortcut_file_name("gra_1-x"), "gra_1-x (Remote Play).bat");
    }

    #[test]
    fn shortcut_script_quotes_both_paths() {
        let script = shortcut_script(
            Path::new("C:/Program Files/rpf.exe"),
            Path::new("D:/My Games/game.exe"),
        );
        assert_eq!(
            script,
            "@echo off\r\nstart \"\" \"C:/Program Files/rpf.exe\" --run \"D:/My Games/game.exe\"\r\n"
        );
    }
}
