//! Local-only Steam overlay prototype. The Steam plugin can only control the MKW test shortcut.

use crate::config::Config;
#[cfg(windows)]
use crate::session::{GuestInputs, Session};
use crate::session::{HostCommand, HostEvent};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::fs::{self, File, OpenOptions};
#[cfg(windows)]
use std::io::{Read, Seek, SeekFrom};
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::ptr::null;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateProcessW, OpenProcess, PROCESS_INFORMATION, PROCESS_SYNCHRONIZE,
    STARTUPINFOW, WaitForSingleObject,
};

#[cfg(windows)]
const MKW_GAME_ID: u64 = 11084762261124808704;

fn mailbox(pid: u32) -> PathBuf {
    crate::runner::get_log_path().with_file_name(format!("steam-overlay-{pid}"))
}

const ACTIONS: [(&str, HostCommand); 3] = [
    ("stop", HostCommand::Stop),
    ("motion-on", HostCommand::SetMotion(true)),
    ("motion-off", HostCommand::SetMotion(false)),
];

#[cfg(windows)]
struct GameProcess(HANDLE);

#[cfg(windows)]
impl GameProcess {
    fn open(pid: u32) -> Result<Self> {
        ensure!(pid != 0, "Missing Steam overlay process ID");
        // Keep a handle to the original process to avoid following a reused PID.
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        ensure!(!handle.is_null(), "MKW is no longer running");
        let process = Self(handle);
        let steam = crate::steam::SteamInstallation::detect()?;
        let mut log = File::open(steam.steam_path.join("logs/gameprocess_log.txt"))?;
        let tail = log.metadata()?.len().saturating_sub(262_144);
        log.seek(SeekFrom::Start(tail))?;
        let mut data = Vec::new();
        log.take(262_144).read_to_end(&mut data)?;
        let launched = format!("AppID {MKW_GAME_ID} adding PID {pid} as a tracked process");
        let exited = format!("AppID {MKW_GAME_ID} no longer tracking PID {pid},");
        let text = String::from_utf8_lossy(&data);
        let tracked = text
            .lines()
            .rev()
            .find(|line| line.contains(&launched) || line.contains(&exited));
        ensure!(
            tracked
                .is_some_and(|line| line.contains(&launched)
                    && line.to_ascii_lowercase().contains("mkw.exe"))
                && process.running(),
            "Steam is not tracking this window as the MKW shortcut"
        );
        Ok(process)
    }

    fn running(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
    }
}

#[cfg(windows)]
impl Drop for GameProcess {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

#[cfg(windows)]
fn spawn_host(pid: u32) -> Result<()> {
    let exe = std::env::current_exe()?;
    let wide_exe: Vec<_> = exe.as_os_str().encode_wide().chain([0]).collect();
    let mut command: Vec<_> = [u16::from(b'"')]
        .into_iter()
        .chain(exe.as_os_str().encode_wide())
        .chain(format!("\" --steam-overlay-host {pid}").encode_utf16())
        .chain([0])
        .collect();
    let mut startup: STARTUPINFOW = unsafe { std::mem::zeroed() };
    startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut process: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

    // Millennium collects the short-lived action's output. The session host must not
    // inherit that pipe or the call will wait until the session ends.
    let started = unsafe {
        CreateProcessW(
            wide_exe.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_NO_WINDOW,
            null(),
            null(),
            &startup,
            &mut process,
        )
    };
    if started == 0 {
        return Err(std::io::Error::last_os_error())
            .context("Could not start the Steam overlay host");
    }
    unsafe {
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
    Ok(())
}

pub fn dispatch(pid: u32, action: &str) -> Result<()> {
    let dir = mailbox(pid);
    if action == "start-desktop" {
        #[cfg(windows)]
        {
            let _game = GameProcess::open(pid)?;
            fs::create_dir_all(&dir)?;
            spawn_host(pid)?;
        }
        #[cfg(unix)]
        anyhow::bail!("Use the Library launch button on this platform.");
    } else if let Some(value) = action.strip_prefix("bitrate-") {
        let mbps = value.parse::<u32>()?;
        Config::stream_bitrate_kbps(mbps)?;
        let mut config = Config::load();
        config.stream_bitrate_mbps = mbps;
        config.save()?;
    } else {
        ensure!(
            ACTIONS.iter().any(|(name, _)| *name == action),
            "Unknown Steam overlay action"
        );
        let _ = File::create(dir.join(action))?;
    }
    Ok(())
}

#[derive(Serialize)]
struct State {
    active: bool,
    library_appid: Option<u32>,
    launch_attempt: Option<String>,
    overlay_appid: Option<u32>,
    group_id: Option<u32>,
    status: String,
    error: Option<String>,
    motion: bool,
    heartbeat: u64,
}

impl State {
    fn apply(&mut self, event: HostEvent) -> bool {
        match event {
            HostEvent::Status(message) => self.status = message,
            HostEvent::Error(message) => self.error = Some(message),
            HostEvent::Link(_) | HostEvent::Player { .. } => {}
            HostEvent::Ready { group_id } => {
                self.group_id = Some(group_id);
                self.status = "Ready for guests.".into();
            }
            HostEvent::GuestConnected => self.status = "Guest connected.".into(),
            HostEvent::MotionDisabled => self.motion = false,
            HostEvent::Stopped => return false,
        }
        true
    }
    fn write(&mut self, dir: &Path) -> Result<()> {
        self.heartbeat = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let temp = dir.join("state.tmp");
        fs::write(&temp, serde_json::to_vec(self)?)?;
        fs::rename(temp, dir.join("state.json"))?;
        Ok(())
    }
}

#[cfg(windows)]
pub fn run(pid: u32, config: &Config) -> Result<()> {
    let dir = mailbox(pid);
    let _lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("host.lock"))?;
    _lock
        .try_lock()
        .context("The Steam overlay already owns a session for this window")?;
    for (action, _) in ACTIONS {
        let _ = fs::remove_file(dir.join(action));
    }
    let mut state = State {
        active: true,
        library_appid: None,
        launch_attempt: None,
        overlay_appid: None,
        group_id: None,
        status: "Starting Remote Play Together…".into(),
        error: None,
        motion: config.forward_motion,
        heartbeat: 0,
    };
    state.write(&dir)?;
    let result = run_session(pid, &dir, &mut state);
    state.active = false;
    state.group_id = None;
    if let Err(error) = &result {
        state.error = Some(format!("{error:#}"));
    }
    state.status = "Session ended.".into();
    state.write(&dir)?;
    result
}

#[cfg(windows)]
fn run_session(pid: u32, dir: &Path, state: &mut State) -> Result<()> {
    let game = GameProcess::open(pid)?;
    let inputs = GuestInputs {
        keyboard: false,
        mouse: false,
        controller: true,
    };
    let mut host = Session::start_for_shortcut(MKW_GAME_ID, inputs)?;
    let mut last_write = Instant::now();
    while game.running() {
        let mut changed = false;
        for (action, command) in ACTIONS {
            if fs::remove_file(dir.join(action)).is_err() {
                continue;
            }
            if command == HostCommand::Stop {
                return Ok(());
            }
            if let HostCommand::SetMotion(on) = command {
                state.motion = on;
            }
            host.send(command);
            changed = true;
        }
        match host.events.recv_timeout(Duration::from_millis(150)) {
            Ok(event) => {
                changed = true;
                if !state.apply(event) {
                    break;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                anyhow::bail!(
                    "{}",
                    state
                        .error
                        .as_deref()
                        .unwrap_or("The Remote Play host exited unexpectedly.")
                )
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
        if changed || last_write.elapsed() >= Duration::from_secs(1) {
            state.write(dir)?;
            last_write = Instant::now();
        }
    }
    Ok(())
}

#[cfg(unix)]
pub fn run(_pid: u32, _config: &Config) -> Result<()> {
    anyhow::bail!("Use --library-launch on this platform.")
}

/// A library launch owns its game and hosts on the native Steam overlay. No eframe window is created.
pub fn run_library(appid: u32, config: &Config, launch_attempt: Option<String>) -> Result<()> {
    let game = crate::library::LibraryGame::resolve(appid)?;
    let inputs = config.guest_inputs(&game.target);
    let dir = mailbox(0);
    fs::create_dir_all(&dir)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("host.lock"))?;
    lock.try_lock()
        .context("An RPF library session is already running.")?;
    for (action, _) in ACTIONS {
        let _ = fs::remove_file(dir.join(action));
    }
    let mut state = State {
        active: true,
        library_appid: Some(appid),
        launch_attempt,
        overlay_appid: Some(game.plan.overlay_appid(game.shortcut_appid)),
        group_id: None,
        status: "Starting Remote Play Together…".into(),
        error: None,
        motion: config.forward_motion,
        heartbeat: 0,
    };
    let launch = crate::runner::start_planned_launch(game, inputs)?;
    state.write(&dir)?;
    println!("READY");
    let mut last_write = Instant::now();
    loop {
        let (events, disconnected) = launch.poll();
        let mut finished = disconnected;
        let mut changed = !events.is_empty();
        for event in events {
            if !state.apply(event) {
                finished = true;
            }
        }
        if finished {
            break;
        }
        for (action, command) in ACTIONS {
            if fs::remove_file(dir.join(action)).is_ok() {
                if let HostCommand::SetMotion(on) = command {
                    state.motion = on;
                }
                launch.send(command);
                changed = true;
            }
        }
        if changed || last_write.elapsed() >= Duration::from_secs(1) {
            state.write(&dir)?;
            last_write = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    state.active = false;
    state.group_id = None;
    state.status = "Session ended.".into();
    state.write(&dir)
}
