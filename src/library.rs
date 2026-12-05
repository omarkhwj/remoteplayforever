//! Resolve a library selection from the signed-in user's local Steam installation.
use anyhow::{Context, Result, bail, ensure};
use std::io::{Cursor, Read};
use std::path::PathBuf;

use crate::{runner::LaunchPlan, steam::SteamInstallation};

pub struct LibraryGame {
    pub target: PathBuf,
    pub args: Vec<String>,
    pub plan: LaunchPlan,
    pub shortcut_appid: Option<u32>,
    pub native_overlay: bool,
    pub start_dir: Option<PathBuf>,
}

impl LibraryGame {
    pub fn from_path(target: PathBuf, args: Vec<String>) -> Self {
        let target = crate::runner::clean_target_path(&target);
        Self {
            plan: LaunchPlan::for_target(&target),
            shortcut_appid: None,
            native_overlay: false,
            target,
            args,
            start_dir: None,
        }
    }

    pub fn resolve(appid: u32) -> Result<Self> {
        let steam = SteamInstallation::detect()?;
        let account = crate::steam::active_user();
        ensure!(
            account != 0,
            "Sign in to Steam before starting Remote Play Together."
        );
        if appid & 0x80000000 == 0 {
            let app = steam
                .get_installed_apps()
                .into_iter()
                .find(|app| app.appid == appid)
                .context("Install this game on the host before starting Remote Play Together.")?;
            ensure!(
                app.install_dir.is_dir(),
                "The game installation is missing."
            );
            return Ok(Self {
                target: app.executable.unwrap_or(app.install_dir),
                args: vec![],
                plan: LaunchPlan::SteamApp { appid },
                shortcut_appid: None,
                native_overlay: true,
                start_dir: None,
            });
        }
        let path = steam
            .steam_path
            .join("userdata")
            .join(account.to_string())
            .join("config/shortcuts.vdf");
        let bytes =
            std::fs::read(path).context("Could not read this account's Steam shortcuts.")?;
        let entry = shortcut(&bytes, appid)?;
        let start_dir = PathBuf::from(entry.start_dir.trim_matches('"'));
        let mut target = PathBuf::from(entry.exe.trim_matches('"'));
        if target.is_relative() {
            target = start_dir.join(target);
        }
        let mut args = split_options(&entry.options)?;
        // A shortcut previously configured to launch through RPF already contains the game.
        if target.file_name().is_some_and(|n| {
            n.eq_ignore_ascii_case("remoteplayforever.exe") || n == "remoteplayforever"
        }) {
            if args.first().is_some_and(|a| a == "--run" || a == "-r") {
                args.remove(0);
            }
            ensure!(
                !args.is_empty(),
                "This shortcut opens RPF without selecting a game."
            );
            target = PathBuf::from(args.remove(0));
            if target.is_relative() {
                target = start_dir.join(target);
            }
        }
        ensure!(
            crate::platform::is_game_path(&target),
            "This shortcut needs a native game executable (or a macOS .app)."
        );
        ensure!(
            start_dir.as_os_str().is_empty() || start_dir.is_dir(),
            "The shortcut's Start In folder does not exist."
        );
        Ok(Self {
            target,
            args,
            plan: LaunchPlan::External,
            shortcut_appid: Some(appid),
            native_overlay: true,
            start_dir: (!start_dir.as_os_str().is_empty()).then_some(start_dir),
        })
    }
}

#[derive(Default)]
struct Shortcut {
    id: u32,
    exe: String,
    options: String,
    start_dir: String,
}

// Binary KeyValues uses nested objects, zero-terminated strings and little-endian integers.
fn shortcut(data: &[u8], wanted: u32) -> Result<Shortcut> {
    fn string<'a>(src: &mut Cursor<&'a [u8]>) -> Result<&'a [u8]> {
        let bytes = &src.get_ref()[src.position() as usize..];
        let end = bytes
            .iter()
            .position(|b| *b == 0)
            .context("Unterminated Steam shortcut field")?;
        src.set_position(src.position() + end as u64 + 1);
        Ok(&bytes[..end])
    }
    let mut src = Cursor::new(data);
    let mut depth = 0usize;
    let mut entry = Shortcut::default();
    loop {
        let mut kind = [0];
        src.read_exact(&mut kind)?;
        if kind == [8] {
            if depth == 2 && entry.id == wanted {
                return Ok(entry);
            }
            if depth == 0 {
                break;
            }
            depth -= 1;
            continue;
        }
        let key = string(&mut src)?;
        match kind[0] {
            0 => {
                if depth == 0 {
                    ensure!(
                        key.eq_ignore_ascii_case(b"shortcuts"),
                        "Invalid shortcuts file"
                    );
                }
                if depth == 1 {
                    entry = Shortcut::default();
                }
                depth += 1;
            }
            1 => {
                let value = string(&mut src)?;
                if depth == 2 {
                    for (name, dest) in [
                        (b"exe".as_slice(), &mut entry.exe),
                        (b"launchoptions".as_slice(), &mut entry.options),
                        (b"startdir".as_slice(), &mut entry.start_dir),
                    ] {
                        if key.eq_ignore_ascii_case(name) {
                            *dest = std::str::from_utf8(value)?.to_owned();
                        }
                    }
                }
            }
            2 => {
                let mut bytes = [0; 4];
                src.read_exact(&mut bytes)?;
                if depth == 2 && key.eq_ignore_ascii_case(b"appid") {
                    entry.id = u32::from_le_bytes(bytes);
                }
            }
            t => bail!("Unsupported Steam shortcut field type {t}"),
        }
    }
    bail!("Steam shortcut {wanted} was not found in the signed-in account.")
}

#[cfg(windows)]
fn split_options(options: &str) -> Result<Vec<String>> {
    use windows_sys::Win32::{Foundation::LocalFree, UI::Shell::CommandLineToArgvW};
    let line: Vec<_> = format!("game {options}")
        .encode_utf16()
        .chain([0])
        .collect();
    let mut count = 0;
    unsafe {
        let argv = CommandLineToArgvW(line.as_ptr(), &mut count);
        ensure!(
            !argv.is_null(),
            "Could not read the shortcut launch options."
        );
        let args = std::slice::from_raw_parts(argv, count as usize)
            .iter()
            .skip(1)
            .map(|&arg| {
                let mut len = 0;
                while *arg.add(len) != 0 {
                    len += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(arg, len))
            })
            .collect();
        LocalFree(argv.cast());
        Ok(args)
    }
}

#[cfg(unix)]
fn split_options(options: &str) -> Result<Vec<String>> {
    shlex::split(options).context("Unbalanced quotes in shortcut launch options")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    #[test]
    fn unix_options_preserve_quoted_paths_without_evaluating_shell_syntax() {
        assert_eq!(
            split_options("'my game' \"two words\" '' '$HOME;$(id)' escaped\\ space").unwrap(),
            ["my game", "two words", "", "$HOME;$(id)", "escaped space"]
        );
        assert!(split_options("'unterminated").is_err());
    }

    #[test]
    fn reads_selected_shortcut_and_preserves_quoted_arguments() {
        let data = b"\x00shortcuts\0\x000\0\x02appid\0\x02\0\0\x80\x01Exe\0first.exe\0\x08\x001\0\x01Exe\0second.exe\0\x00tags\0\x010\0tag\0\x08\x02appid\0\x01\0\0\x80\x01LaunchOptions\0\"my game.nsp\" --play\0\x08\x08\x08";
        let row = shortcut(data, 0x80000001).unwrap();
        assert_eq!(row.exe, "second.exe");
        assert_eq!(
            split_options(&row.options).unwrap(),
            ["my game.nsp", "--play"]
        );
        assert!(shortcut(data, 3).is_err());
    }
}
