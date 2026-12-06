#![windows_subsystem = "windows"]

mod compat;
mod config;
mod gui;
mod i18n;
mod installer;
mod library;
mod motion;
mod overlay;
mod platform;
mod rpt;
mod runner;
mod session;
mod steam;
mod steam_client;
mod steam_overlay_bridge;
mod ui;
mod update;

use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug, Default, Clone)]
#[command(
    name = "remoteplayforever",
    about = "Steam Remote Play Together for any game, Steam or not",
    version
)]
struct Cli {
    /// Check Steam's native interfaces without creating a session
    #[arg(long)]
    diagnose_steam: bool,

    /// Run a game from a Steam game's Launch Options and let Steam manage its guests
    #[cfg(target_os = "macos")]
    #[arg(long, value_name = "GAME", conflicts_with = "run")]
    steam_launch_target: Option<PathBuf>,

    #[arg(long, hide = true, num_args = 2)]
    steam_overlay_action: Vec<String>,

    #[arg(long, hide = true)]
    steam_overlay_host: Option<u32>,

    #[arg(long, hide = true)]
    library_dispatch: Option<u32>,
    #[arg(long, hide = true)]
    library_attempt: Option<String>,
    #[arg(long, hide = true)]
    library_launch: Option<u32>,
    #[arg(long, hide = true, requires = "overlay_launch")]
    overlay_start_dir: Option<PathBuf>,

    /// Game executable to launch with a Remote Play Together session
    #[arg(short, long)]
    run: Option<PathBuf>,

    /// Command-line arguments passed to the game
    #[arg(short, long, num_args = 1..)]
    args: Vec<String>,

    /// Use the console interface instead of the window
    #[arg(long)]
    cli: bool,

    /// List installed Steam games and exit
    #[arg(long)]
    list_games: bool,

    #[arg(long, hide = true)]
    motion_worker: Option<String>,

    /// Internal: session host process for the given AppID
    #[arg(long, hide = true, value_name = "APPID")]
    host_session: Option<u32>,

    #[arg(long, hide = true, requires = "host_session")]
    inspect_overlay_pid: Option<u32>,

    /// Open Steam's host controls for a running Remote Play Together group.
    #[arg(long, hide = true, requires = "host_session")]
    show_host_overlay: bool,

    #[arg(long, hide = true, requires = "host_session", num_args = 2)]
    enable_guest_controller: Vec<u64>,

    /// Internal: start a non-Steam game with the Steam overlay under the given game id
    #[arg(long, hide = true, value_name = "GAMEID")]
    overlay_launch: Option<u64>,

    /// Internal (session host): stream the desktop instead of the game window
    #[arg(long, hide = true)]
    desktop_stream: bool,

    #[arg(long, hide = true, requires = "host_session")]
    invite_from_overlay: bool,

    /// Internal (session host): guests start without the keyboard
    #[arg(long, hide = true)]
    no_keyboard: bool,

    /// Internal (session host): guests start without the mouse
    #[arg(long, hide = true)]
    no_mouse: bool,

    /// Internal (session host): guests start without a controller
    #[arg(long, hide = true)]
    no_controller: bool,

    /// A dropped game file, or extra arguments for the game
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub extra_args: Vec<String>,
}

fn main() -> Result<()> {
    #[cfg(windows)]
    unsafe {
        // If launched from an existing console (PowerShell / cmd), attach to it so stdout works.
        // If launched from Explorer or Steam, this fails silently and creates NO window.
        windows_sys::Win32::System::Console::AttachConsole(u32::MAX);
        // UTF-8 console output (non-ASCII text, box drawing)
        windows_sys::Win32::System::Console::SetConsoleOutputCP(65001);
    }

    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {}", info);
        runner::log(&msg);
    }));

    let mut cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e)
            if matches!(
                e.kind(),
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
            ) =>
        {
            let _ = e.print();
            return Ok(());
        }
        Err(e) => {
            #[cfg(target_os = "macos")]
            if std::env::args_os().nth(1).as_deref() == Some("--steam-launch-target".as_ref()) {
                return Err(e.into());
            }
            runner::log(&format!("Cli parse fallback: {}", e));
            Cli::default()
        }
    };

    if cli.diagnose_steam {
        return rpt::diagnose();
    }

    #[cfg(target_os = "macos")]
    if let Some(target) = &cli.steam_launch_target {
        use anyhow::Context;
        use std::os::unix::process::CommandExt;

        // Steam appends its original %command% after "--". Only --args belongs to the target.
        let executable = platform::executable_path(target)?;
        let err = runner::command_for(&executable).args(&cli.args).exec();
        return Err(err).with_context(|| format!("Could not launch {}", executable.display()));
    }

    if let Some(id) = cli.library_dispatch {
        // The windowless worker owns the session after the library action returns.
        let result = (|| -> Result<()> {
            use std::io::{BufRead, BufReader};
            use std::process::{Command, Stdio};
            let mut cmd = Command::new(std::env::current_exe()?);
            if let Some(attempt) = &cli.library_attempt {
                cmd.arg("--library-attempt").arg(attempt);
            }
            let mut child = cmd
                .arg("--library-launch")
                .arg(id.to_string())
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            let mut line = String::new();
            BufReader::new(child.stdout.take().unwrap()).read_line(&mut line)?;
            if line.trim() != "READY" {
                anyhow::bail!(
                    "{}",
                    if line.is_empty() {
                        "The background RPF host did not start."
                    } else {
                        line.trim()
                    }
                );
            }
            Ok(())
        })();
        if let Err(error) = result {
            println!("{}", serde_json::json!({ "error": format!("{error:#}") }));
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(address) = cli.motion_worker {
        return motion::worker(&address);
    }

    let mut config = config::Config::load();
    i18n::set_language(config.language);

    if let Some(id) = cli.library_launch {
        let result = steam_overlay_bridge::run_library(id, &config, cli.library_attempt);
        if let Err(error) = &result {
            runner::log(&format!("Library session: {error:#}"));
            let _ = std::io::Write::write_fmt(&mut std::io::stdout(), format_args!("{error:#}\n"));
        }
        return result;
    }
    if let [pid, action] = cli.steam_overlay_action.as_slice() {
        let result = steam_overlay_bridge::dispatch(pid.parse()?, action);
        if let Err(error) = result {
            runner::log(&format!("Steam overlay action {action}: {error:#}"));
            println!("{}", serde_json::json!({ "error": format!("{error:#}") }));
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(pid) = cli.steam_overlay_host {
        return steam_overlay_bridge::run(pid, &config);
    }

    // Helper processes are children of this same executable; they must not run the app startup below.
    if let Some(game_id) = cli.overlay_launch {
        let Some((target, args)) = cli.extra_args.split_first() else {
            std::process::exit(2)
        };
        std::process::exit(overlay::run_launcher(
            game_id,
            std::path::Path::new(target),
            args,
            cli.overlay_start_dir.as_deref(),
        ));
    }
    if let Some(appid) = cli.host_session {
        if cli.show_host_overlay {
            return rpt::show_host_overlay(appid);
        }
        if let Some(pid) = cli.inspect_overlay_pid {
            std::process::exit(rpt::inspect_overlay_group(appid, pid));
        }
        if let [steam_id, guest_id] = cli.enable_guest_controller.as_slice() {
            std::process::exit(rpt::enable_guest_controller(appid, *steam_id, *guest_id));
        }
        let inputs = session::GuestInputs {
            keyboard: !cli.no_keyboard,
            mouse: !cli.no_mouse,
            controller: !cli.no_controller,
        };
        std::process::exit(rpt::run_host(
            appid,
            cli.desktop_stream,
            inputs,
            &config,
            cli.invite_from_overlay,
        ));
    }

    runner::log("--- RemotePlayForever started ---");
    runner::log(&format!("Args: {:?}", std::env::args().collect::<Vec<_>>()));

    // If cli.run is a partial path because of unquoted spaces in CLI arguments:
    if let Some(ref r) = cli.run
        && !r.exists()
        && !cli.extra_args.is_empty()
    {
        let mut combined = r.to_string_lossy().to_string();
        let mut matched_index = None;
        for (idx, arg) in cli.extra_args.iter().enumerate() {
            combined.push(' ');
            combined.push_str(arg);
            let test_p = PathBuf::from(&combined);
            if test_p.exists() {
                cli.run = Some(test_p);
                matched_index = Some(idx);
                break;
            }
        }
        if let Some(idx) = matched_index {
            cli.extra_args.drain(0..=idx);
        }
    }

    // Support drag & drop or a direct executable argument:
    if cli.run.is_none()
        && let Some(first) = cli.extra_args.first().cloned()
    {
        let path = PathBuf::from(&first);
        if crate::platform::is_game_path(&path)
            || (cfg!(windows)
                && path.is_file()
                && path.extension().is_some_and(|e| e == "bat" || e == "cmd"))
        {
            cli.run = Some(path);
            cli.extra_args.remove(0);
            if cli.args.is_empty() {
                cli.args = cli.extra_args.clone();
            }
        }
    }

    if let Err(e) = run_app(cli, &mut config) {
        runner::log(&format!("FATAL ERROR in run_app: {:?}", e));
        eprintln!(
            "\n{}: {:?}",
            i18n::tr(
                "RemotePlayForever failed",
                "Wystąpił błąd w RemotePlayForever"
            ),
            e
        );
        eprintln!(
            "{}: {}",
            i18n::tr("Log", "Log"),
            runner::get_log_path().display()
        );
        return Err(e);
    }
    runner::log("run_app finished cleanly");

    Ok(())
}

fn run_app(cli: Cli, config: &mut config::Config) -> Result<()> {
    let steam_inst = steam::SteamInstallation::detect().ok();

    if cli.list_games {
        if let Some(ref steam) = steam_inst {
            let apps = steam.get_installed_apps();
            println!(
                "{} ({}):",
                i18n::tr("Installed Steam games", "Zainstalowane gry Steam"),
                apps.len()
            );
            for app in apps {
                println!(
                    "- {} (AppID: {}) [{}]",
                    app.name,
                    app.appid,
                    app.install_dir.display()
                );
            }
        } else {
            eprintln!(
                "{}",
                i18n::tr(
                    "Steam installation not found.",
                    "Nie wykryto instalacji Steam."
                )
            );
        }
        return Ok(());
    }

    if cli.cli {
        if let Some(ref target) = cli.run {
            config.add_recent(target, &cli.args);
            return ui::UI::launch_and_wait(config, target, &cli.args);
        }
        return ui::UI::main_menu(config.clone(), steam_inst);
    }

    let autostart = cli
        .run
        .map(|target| library::LibraryGame::from_path(target, cli.args));
    gui::RemotePlayApp::run(autostart).map_err(|e| anyhow::anyhow!("{e}"))
}
