# macOS and Linux hosts (experimental)

The native helper and the Millennium plugin can now be built for macOS and Linux. Windows remains supported. This port uses Steam's installed native client library; it does not run the Windows helper through Wine.

## Validation status

- macOS Apple Silicon: local tests pass; the signed-in desktop Steam client resolves 151 Remote Play methods. A standalone non-Steam session produced an invite and connected a guest, who confirmed desktop video and game audio. Group creation and teardown also passed separate local checks. The motion worker initializes and shuts down successfully; no guest motion data has been tested.
- macOS Intel: the x86_64 helper resolves the same interfaces when run through Rosetta on Apple Silicon. This is not a test on physical Intel hardware.
- Linux: build and automated tests are covered by CI. A signed-in Linux host with a connected guest has not been tested.
- A Linux Steam Link guest received live Mario Party video from an Apple Silicon host. Its virtual Xbox controller operated the guest's welcome screen. Mac Steam assigned the guest a controller slot, and a Metal test game loaded the overlay and opened the virtual gamepad. The guest then showed “Input is temporarily disabled while the host is busy.” The foreground test game received no buttons. A separate RPF session for Stardew Valley reproduced the message after the game had focus.
- End-to-end guest controller input is blocked on this Mac setup. Native overlay guest management, guest motion forwarding, and Linux hosting still need verification. The [controller fixture](../tools/remote-play-fixture/README.md) can repeat the guest input check without a second person.

The Steam interfaces are undocumented and change across client releases. Run `remoteplayforever --diagnose-steam` to check the installed client without creating an invite or starting a stream.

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

On macOS, non-Steam sessions use Steam's desktop group (AppID 0), separately from the overlay's identity. Live testing found that a group under AppID 480 could report ready without returning an invite link. Mac Library launches use the shortcut's full 64-bit GameID for the overlay. This lets Steam select the shortcut's configured controller layout. Direct path launches use the fallback layout. Use the standalone RPF window's invite link while native overlay controls remain unverified. If a guest connects but gets no picture and Steam's `logs/streaming_log.txt` reports `The user declined TCCs for application, window, display capture`, enable Steam under **System Settings → Privacy & Security → Screen & System Audio Recording**, then follow macOS's restart prompt and reconnect.

Steam can also start ReplayKit capture inside the game. During live testing, macOS displayed **Allow screen capture in…** with the game's bundle identifier and process ID. This is separate from Steam's Screen Recording permission. Only approve the identified game when you intend to share it. Switching between game and overlay windows restarted capture; after approval, ReplayKit logged that subsequent starts in that session were exempt from another alert. Relaunching Mario Party under a new process ID produced a fresh prompt. A separate native Metal test game also requested consent. We have found no supported RPF setting that reuses this approval across game processes. Use the standalone RPF window for invites and guest input permissions; native overlay guest management is not yet validated.

## Steam Library and overlay integration

Install a Millennium version with Lua/`.star` plugin support for your host OS first. Follow [Millennium's installation instructions](https://docs.steambrew.app/users/getting-started/installation) and [its platform-specific source instructions](https://github.com/SteamClientHomebrew/Millennium). This project does not install or patch Millennium on Unix. Its macOS runtime availability is separate from RPF's standalone helper support.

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
6. Record OS/CPU, Steam client version/channel, Millennium version, game, and guest device. Redact invite links and account identifiers from shared logs.
