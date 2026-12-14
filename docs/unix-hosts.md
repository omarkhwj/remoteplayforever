# macOS and Linux hosts (experimental)

The native helper and the Millennium plugin can now be built for macOS and Linux. Windows remains supported. This port uses Steam's installed native client library; it does not run the Windows helper through Wine.

## Validation status

- **macOS on Apple Silicon.** The signed-in stable client exposed 151 Remote Play methods. A Linux Steam Link guest received video and audio. In Big Picture, Steam created an invite and listed the guest. Disabling their controller blocked the entire test sequence. Enabling it delivered all 12 button transitions to player one. Closing the application ended that stream.
- **Virtual controllers.** Select a standard Gamepad layout in Steam Input. With an action-only layout, the host received no gamepad buttons. On one Mac, GameController listed the virtual device but delivered no events. The [NXNative fallback](https://github.com/seedds/nxnative/commit/383cfa463) observes virtual HID input automatically. The earlier PR build passed a live button test. The revised upstream implementation passed local controller tests and awaits another live run.
- **Mac guest motion.** The Linux guest measured rotation in both directions. The host received zero gyro and acceleration values across 600 samples. Buttons worked on the same connection.
- **Intel Macs.** The x86_64 helper resolved the Steam interfaces under Rosetta on Apple Silicon. Physical Intel hardware is untested.
- **Linux.** On both x86-64 and ARM64, the helper launched a native test target with the matching stable and beta overlays. Both client libraries reached the Steam connection check in containers. A signed-in Linux desktop host still needs an end-to-end session.
- **Steam beta.** On Apple Silicon, stable and public beta each loaded the overlay in a native app, created an invite and closed the group. Both channels passed the plugin checks for hook placement, syntax and guest-window routing. A connected beta guest and Millennium on macOS remain unverified.

Run `remoteplayforever --diagnose-steam` with Steam running and signed in. Use the installed client library for that same build. A beta library connected to a stable desktop client caused a Steam IPC error and crashed the helper during testing.

If Steam signs in but invitations never arrive, wait for the Library to finish loading. Check the last `SetLoginState` entry in Steam's `logs/steamui_login.txt`. If it stays at `WaitingForLibraryReady`, check that Steam can access any external libraries. Both Mac channels returned links once the Library reached `Success`.

## Build the helper

Install stable Rust. On macOS, also install Apple's command-line developer tools. On Debian/Ubuntu, install the native build dependencies:

```sh
sudo apt-get install build-essential pkg-config libxkbcommon-dev libwayland-dev \
  libgl1-mesa-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev
```

Then, from the repository root:

```sh
cargo test --locked
cargo build --release --locked
./target/release/remoteplayforever --diagnose-steam
```

The helper must match the architecture of Steam's `steamclient` library. Current macOS Steam ships both ARM64 and x86_64 slices. An older Intel-only Steam installation needs an x86_64 helper and Rosetta on Apple Silicon. You can build that helper with `rustup target add x86_64-apple-darwin` followed by `cargo build --release --locked --target x86_64-apple-darwin`.

Linux support targets the native desktop Steam installation, including `~/.steam/steam`, `~/.steam/root`, and `$XDG_DATA_HOME/Steam` (default `~/.local/share/Steam`). Flatpak/Snap sandboxes are not supported by this installer. For an alternate native data directory, set `RPF_STEAM_PATH` to its absolute path.

## Standalone use

The standalone UI does not require Millennium:

```sh
./target/release/remoteplayforever
./target/release/remoteplayforever --run '/path/to/native/game'
./target/release/remoteplayforever --run '/Applications/Emulator.app'
```

On macOS, drag a `.app` onto the window or enter its path. RPF reads `CFBundleExecutable` from the bundle and starts that executable directly so it can inherit the Steam overlay and RPF can track its lifetime. Linux targets must have execute permission. Desktop shortcuts are `.command` files on macOS and executable `.sh` files on Linux.

Installed Steam games launch through Steam, preserving its selected compatibility tool (including Proton on Linux). Direct non-Steam launches and non-Steam Library shortcuts require a native executable or macOS `.app`. Windows `.exe`, Wine commands, Flatpak commands, `.desktop` entries, and shell expressions in launch options are not translated into native launch commands. Shortcut arguments support quotes and escapes; they are not evaluated by a shell.

For non-Steam games, guests see the desktop, as on Windows. macOS may ask for screen/audio recording and input permissions for Steam. Hardened runtime/library validation can prevent some Mac applications from loading Steam's overlay; RPF does not change their signatures or bypass OS protections. On Linux, capture and input availability depend on the desktop session and Steam; start with X11 when diagnosing Wayland problems. CLI clipboard support uses `pbcopy` on macOS, `wl-copy` on Wayland, or `xclip` on X11.

On macOS, non-Steam sessions use Steam's desktop group for invites. Mac Library launches use the shortcut's full 64-bit GameID for the overlay. This lets Steam select the shortcut's configured controller layout. On macOS, a direct path launch also uses the Library layout when its executable and arguments identify one shortcut. Extra arguments can use the sole shortcut for an executable if that shortcut has no arguments. Other launches use the fallback layout. For direct launches, manage guests in the standalone RPF window. If a guest connects but gets no picture and Steam's `logs/streaming_log.txt` reports `The user declined TCCs for application, window, display capture`, enable Steam under **System Settings → Privacy & Security → Screen & System Audio Recording**, then follow macOS's restart prompt and reconnect.

Steam may also start ReplayKit capture inside the application. macOS can request consent for each new process, even after you grant Steam screen recording access. Check the bundle identifier shown in RPF before approving. To stop repeated requests, end the session.

## Native guest controls in Big Picture

Use an installed native Steam application that supports Remote Play Together. Steam displays that Library entry’s name and records playtime against it. The target receives Steam’s environment, including its overlay and controller layout. This mode relies on Steam for guest management and runs without Millennium or RPF’s standalone bitrate and motion workers.

1. Save the entry’s existing **Properties → General → Launch Options**.
2. Enter one line using absolute paths. Keep the final `-- %command%` so Steam’s original arguments stay separate from the target’s. On Linux, use a native executable with execute permission and a native Library entry. The helper replaces the original command and skips any compatibility wrapper in it.

   macOS

   ```text
   "/absolute/path/to/remoteplayforever" --steam-launch-target "/Applications/Example.app" -- %command%
   ```

   Linux

   ```text
   "/absolute/path/to/remoteplayforever" --steam-launch-target "/home/user/apps/example" -- %command%
   ```

   Put target arguments such as `--args=--no-launcher` before the separator. The target runs from its executable’s directory.
3. In **Big Picture**, press **Play**. Open **Shift+Tab → Friends & Chat** and select the gamepad with broadcast waves. Choose **Add Guest**, then the guest row and **Copy Link**.
4. Use the guest row to control keyboard, mouse and controller access or to remove the guest. Close the overlay before testing input. Restore the saved Launch Options to launch the original application again.

## Steam Library and overlay integration

The [Millennium release](https://github.com/SteamClientHomebrew/Millennium/releases/tag/v3.7.0) ships Linux and Windows binaries. [Mac runtime support](https://github.com/SteamClientHomebrew/Millennium/pull/841) is under review. On macOS, use Big Picture for native guest controls. The tested desktop Friends List failed to open the guest window.

With a compatible [Millennium installation](https://docs.steambrew.app/users/getting-started/installation), the Library button uses Steam’s native icon in a shared bundle or the text **RPT** when the icon is isolated in another module. Check the UI files without editing the Steam installation using Python 3 and Node.js:

```sh
python3 steam-plugin/verify_hooks.py /path/to/steamui
python3 steam-plugin/verify_hooks.py --channel stable
python3 steam-plugin/verify_hooks.py --channel beta
```

The channel checks download Valve’s UI archive to temporary storage, verify its SHA-256 against the platform manifests and run the same checks. Each command prints the tested build.

Build the plugin on **Linux or Windows** with Node.js/npm:

```sh
npm --prefix steam-plugin ci
npm --prefix steam-plugin run build
```

The pinned Starlight 1.1.3 package has no macOS compiler binary. Its resulting `rpf-overlay.star` is portable; copy the archive from a Linux/Windows build or download the plugin artifact from this branch's CI run. Use the helper and plugin from the same commit.

Exit Steam, then install as your ordinary desktop user:

```sh
python3 installer/install_unix.py --helper target/release/remoteplayforever \
  --plugin steam-plugin/rpf-overlay.star --dry-run
python3 installer/install_unix.py --helper target/release/remoteplayforever \
  --plugin steam-plugin/rpf-overlay.star
```

The installer checks that Millennium's plugin directory already exists. Pass `--plugins-dir '/custom/plugins'` if Millennium uses another location. It prints the two destination files before copying, and does not modify Steam or install Millennium. Restart Steam and enable **RemotePlayForever Overlay**.

| File | macOS | Linux |
| --- | --- | --- |
| Helper | `~/Library/Application Support/RemotePlayForever/overlay/remoteplayforever` | `$XDG_DATA_HOME/RemotePlayForever/overlay/remoteplayforever` |
| Settings | `~/Library/Application Support/RemotePlayForever/config.json` | `$XDG_CONFIG_HOME/RemotePlayForever/config.json` |
| Logs/session state | `~/Library/Application Support/RemotePlayForever/` | `$XDG_DATA_HOME/RemotePlayForever/` |
| Plugin | `~/Library/Application Support/Millennium/plugins/com.remoteplayforever.overlay.star` | `$XDG_DATA_HOME/millennium/plugins/com.remoteplayforever.overlay.star` |

Unset or relative XDG paths fall back to `~/.local/share` and `~/.config`. For a manual upgrade, replace the helper and plugin together while Steam is closed. To uninstall, exit Steam and remove those two installed files. Configuration and logs can be retained; shared Millennium remains installed.

## Guest-session acceptance check

1. Start Steam, sign in, and run `--diagnose-steam`.
2. Launch an installed native Steam game, invite a consenting guest, and check video, audio, keyboard/mouse, and controller input.
3. Repeat with a native non-Steam game or emulator. Confirm the overlay appears and the guest controller reaches the game, not just Steam's controller display.
4. If using motion, enable it and verify the emulator receives Cemuhook UDP data. Check the bitrate cap and restoration after exit if that setting is enabled.
5. Close the game and verify that the group ends and the guest can no longer see the host. Also test Stop, a failed launch, and a Steam restart.
6. Record OS/CPU, Steam client version/channel, Millennium version and guest device. Redact application names, application IDs, invite links and account identifiers from shared logs.
