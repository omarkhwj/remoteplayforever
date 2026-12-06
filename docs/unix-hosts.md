# macOS and Linux hosts (experimental)

The native helper and the Millennium plugin can now be built for macOS and Linux. Windows remains supported. This port uses Steam's installed native client library; it does not run the Windows helper through Wine.

## Validation status

- macOS Apple Silicon: local tests pass; the signed-in desktop Steam client resolves 151 Remote Play methods. A standalone non-Steam session produced an invite and connected a guest, who confirmed desktop video and game audio. Group creation and teardown also passed separate local checks. The motion worker initializes and shuts down successfully.
- macOS Intel: the x86_64 helper resolves the same interfaces when run through Rosetta on Apple Silicon. This is not a test on physical Intel hardware.
- Linux: build and automated tests are covered by CI. A signed-in Linux host with a connected guest has not been tested.
- A Linux Steam Link guest sent A–B–A–X and both shoulder buttons to Mario Party on Apple Silicon. With the game in front and its Steam shortcut’s Gamepad layout active, the Mac received the full sequence on Steam’s virtual Xbox controller. A diagnostic NXNative build read the buttons through HID and the guest advanced from the title to the player-count menu with L + R. In the unmodified NX2Apple controller backend, GameController announced the pad but delivered no button events during the same test.
- Using [RetroArch](https://store.steampowered.com/app/1118310/RetroArch/) (1118310) for both the group and overlay produced an invite, connected a Linux Steam Link guest and selected Steam’s basic Xbox Gamepad layout automatically. In a focused diagnostic copy of Mario Party, host HID recorded all 12 press/release transitions. Neither the extended-gamepad profile nor the physical-input profile exposed the tested button presses. This run retained the game’s GameController input reader and filtered synthetic HID duplicates before opening devices. With the same RetroArch identity and the HID reader enabled, Mario Party recorded all 12 transitions in player one’s slot. The Linux guest saw the player-count screen after pressing both shoulders.
- On the Mac, Shift+Tab opened Steam’s overlay during the RetroArch donor test, but the host saw no guest controls. Use the standalone RPF session card for invitations and input permissions on this setup. Disabling controller access stopped guest button presses in Mario Party and re-enabling it restored input. The [controller fixture](../tools/remote-play-fixture/README.md) can repeat the guest input check without a second person.

- **Guest motion on macOS.** A Linux Steam Link guest with a virtual DualShock 4 measured rotations of about +7.09 and −7.09 rad/s and sent working buttons to Mario Party. The Mac identified the remote controller as a PS4 pad, but Steam Input returned zero on every accelerometer and gyro axis across 600 samples. RPF’s Cemuhook receiver also saw zeros. Motion did not reach the game on this setup. The NX2Apple build uses Apple GameController or supported HID motion reports and has no native Cemuhook receiver.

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

On macOS, non-Steam sessions use Steam's desktop group (AppID 0), separately from the overlay's identity. Spacewar (480) reported ready without a link in one Mac session and returned a link in a later session. The desktop group avoids a dependency on Spacewar for invites. Mac Library launches use the shortcut's full 64-bit GameID for the overlay. This lets Steam select the shortcut's configured controller layout. On macOS, a direct path launch also uses the Library layout when its executable and arguments identify one shortcut. Extra arguments can use the sole shortcut for an executable if that shortcut has no arguments. Other launches use the fallback layout. Use the standalone RPF window's invite link while native overlay controls remain unverified. If a guest connects but gets no picture and Steam's `logs/streaming_log.txt` reports `The user declined TCCs for application, window, display capture`, enable Steam under **System Settings → Privacy & Security → Screen & System Audio Recording**, then follow macOS's restart prompt and reconnect.

Steam can also start ReplayKit capture inside the game. During live testing, macOS displayed **Allow screen capture in…** with the game's bundle identifier and process ID. This is separate from Steam's Screen Recording permission. Only approve the identified game when you intend to share it. Switching between game and overlay windows restarted capture; after approval, ReplayKit logged that subsequent starts in that session were exempt from another alert. Stopping the sharing group and inviting the Linux guest into a new group with Mario Party still running also reused the approval. Relaunching Mario Party produced a fresh prompt. Choosing **Don’t Allow** brought the dialog back repeatedly while Steam kept trying to capture. If you want to stop sharing, end the RPF session. The standalone window and CLI show the selected app’s bundle identifier so you can recognize it in the prompt. A separate native Metal test game also requested consent. We have found no supported RPF setting that reuses this approval across game processes. Use the standalone RPF window for invites and guest input permissions; native overlay guest management is not yet validated.

## Steam Library and overlay integration

Install a Millennium version with Lua/`.star` plugin support for your host OS first. Follow [Millennium's installation instructions](https://docs.steambrew.app/users/getting-started/installation) and [its platform-specific source instructions](https://github.com/SteamClientHomebrew/Millennium). The Windows plugin connects an RPF session to Steam’s native guest window. On the tested Mac client, that window lives in `sp.js`. The bundled plugin targets a different JavaScript filename and its compatibility check found no matching window. The pinned Millennium release provides Windows and Linux binaries. Mac runtime support is tracked in [Millennium PR 841](https://github.com/SteamClientHomebrew/Millennium/pull/841).

For comparison, launch an RPT-enabled game directly from the Steam Library, open Shift+Tab and check Friends List for the Remote Play Together invitation. An invite created from the standalone RPF window tests a different path. [Valve’s Remote Play guide](https://store.steampowered.com/remoteplay)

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
