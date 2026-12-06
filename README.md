# RemotePlayForever for Steam — Remote Play Together for non-Steam games

Play local multiplayer games online with friends using **Steam Remote Play Together**, even if the Steam store page doesn’t list Remote Play Together support. You can also host non-Steam games and emulators by adding their Windows executable to your Steam Library. Click the RPT icon beside **Play**, then invite friends through the Steam overlay. Only the host installs RPF and runs the game.

If you’re looking for an **open-source alternative to Parsec for couch co-op**, RPF lets you host through Steam and share guest controllers. The RPF plugin and helper are MIT-licensed. Steam provides the streaming service. Choose a game with a local multiplayer mode so your guests can join as additional players.

This Windows x64 fork is built on **[RemotePlayForever by Kacper Zastocki (KayZedd)](https://github.com/KayZedd/remoteplayforever)**. KayZedd’s project provides the session hosting, guest invites and input support. This fork brings that workflow into Steam’s Library and overlay through a Millennium plugin. RPF runs in the background.

**[Download the Windows installer (.msi) · prerelease](https://github.com/omarkhwj/remoteplayforever/releases/download/steam-0.1.1-preview/RemotePlayForever-for-Steam-0.1.1-preview-x64.msi)**

[Manual install for Millennium users](#manual-install) · [Build from source](#build-from-source)

## macOS and Linux hosts

Native macOS and Linux helper support is available from source on this branch, with a portable Millennium backend and CI builds for Windows, Linux, Intel Mac, and Apple Silicon. It is **experimental**: an Apple Silicon Mac has hosted a connected guest with desktop video and game audio confirmed; a Linux Steam Link guest also received game video. A diagnostic Mario Party build received guest buttons through HID and advanced to the player-count screen. The host saw the Steam overlay but no native guest controls during that test. Linux hosting still needs live validation. See the [Unix host build and installation guide](docs/unix-hosts.md), including the separate Millennium requirement and supported game types. The Windows MSI below remains Windows-only.

## What RPF adds to Remote Play Together

- **Guest controller motion.** RPF forwards motion data through Cemuhook UDP so a compatible emulator on the host can use a guest’s tilt and gyro input.
- **Steam and non-Steam games.** Upstream RPF makes it possible to host installed Steam titles and Windows executable shortcuts, even when the game has no official RPT support. This fork adds the launch button to the Steam Library.
- **Host upload limit per guest.** Set a bitrate cap in Steam so several guests can share your upload bandwidth. The limit applies for the RPF session, and Steam’s previous setting returns when it ends.

## Install on the Windows host

**First install:** use the MSI above. **Already using Millennium?** The [manual ZIP](#manual-install) includes the plugin and the matching Windows helper. This preview is distributed through GitHub.

1. Start Steam once and sign in on the Windows account you’ll use to host. Exit Steam completely.
2. Run the **RemotePlayForever for Steam** MSI. It installs the plugin and its matching helper for the host account and includes Millennium v3.7.0-beta.2 for fresh installations. If Millennium is already present, Setup reuses it. That version is the preview’s tested target.
3. Reopen Steam. In Millennium’s plugin list, enable **RemotePlayForever Overlay** if needed. Open a locally installed game’s Library page and look for the RPT icon beside **Play**.

**Preview status.** The MSI and plugin are unsigned development builds. Installation and plugin activation with default trust settings on a fresh Windows machine are still awaiting verification. Steam client updates can also affect the Library or overlay integration.

On the test host, the Library sometimes displayed “Steam could not confirm that Remote Play Together started” after a successful 480 launch. If the game opened, check the in-game RPT window before launching a second time.

To uninstall, exit Steam and remove **RemotePlayForever for Steam** from Windows **Settings → Apps → Installed apps**. The shared Millennium runtime stays installed.

## How to use Steam Remote Play Together with unsupported games

1. Select a game in your Library. For an emulator or standalone game, add its Windows executable through **Games → Add a Non-Steam Game to My Library** first. You can set the shortcut’s arguments and working directory in its properties.
2. Click **Launch with Remote Play Together** beside **Play**. Regular **Play** still launches the game normally.

![Lichii’s Steam Library page with the Remote Play Together icon beside Play](docs/img/steam-rpt-launch.png)

3. Press **Shift+Tab** and select the **Remote Play Together** tile in the bottom toolbar.
   **Using Lichii?** If Shift+Tab does nothing in the emulator’s game list, launch a game inside Lichii, wait until it starts rendering, then press **Shift+Tab** again.
4. Choose **Invite a Friend** to invite someone from your Steam friends list, or **Invite a Guest** to share a link. Close the game to end the session.

![Steam’s Remote Play Together window in Lichii, showing Invite a Friend and Invite a Guest](docs/img/lichii-rpt-overlay.png)

### What gets shared

| Game launched from the Library | Hosting profile | What guests see |
| --- | --- | --- |
| Installed Steam game | The game’s own Steam AppID | The game window |
| Non-Steam Windows executable shortcut | Spacewar (AppID 480) | Desktop capture, including other windows you switch to |

If Steam shows a guest controller moving but the shortcut game ignores it, open the host overlay’s controller settings **after the guest joins**. Select the guest controller, apply the **Gamepad** template, then return to the game. The Spacewar layout can map buttons differently from a generic gamepad.

### Host settings

**Host bitrate per guest.** On the host, open **Steam → Settings → Remote Play**. Under the advanced host options, find **RPT host bitrate per guest**, enter a limit in Mbps, and click **Save**. Use `50` for a 50 Mbps cap per guest or `0` to keep Steam’s setting. The limit applies to the next RPF session.

**Known prerelease issue:** The bitrate control in the in-game RPT window is unreliable and may be missing. Steam Settings is the supported way to change the limit.

![Steam Remote Play settings showing the RPT host bitrate per guest field and Save button above Advanced Client Options](docs/img/rpt-host-bitrate.png)

- **Motion** on the host’s input row forwards guest controller motion for the current session. It applies to all guests. Each guest selects their own codec preference on their device under **Steam → Settings → Remote Play → Advanced Client Options**.

## Manual install

Use the [manual ZIP](https://github.com/omarkhwj/remoteplayforever/releases/download/steam-0.1.1-preview/RemotePlayForever-for-Steam-0.1.1-preview-x64-manual.zip) if you already run Millennium. It contains the same plugin and helper as the MSI.

1. Exit Steam and extract the ZIP to a temporary folder.
2. Copy `com.remoteplayforever.overlay.star` to the `millennium\plugins` directory inside your Steam installation.
3. Open `%LOCALAPPDATA%` in File Explorer. Create the `RemotePlayForever\overlay` subfolder if needed and copy `remoteplayforever.exe` there.
4. Reopen Steam and enable **RemotePlayForever Overlay** in Millennium.

For a manual upgrade, exit Steam and replace both files together. For a manual uninstall, exit Steam and remove those two files. The helper starts automatically when the plugin needs it.

## Build from source

On Windows x64, install stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools and Windows SDK, Node.js with npm, and Python 3.11 or newer. From a checkout of this fork’s Steam integration branch, run in PowerShell:

```powershell
cargo test --locked
cargo build --release --locked
npm --prefix steam-plugin ci
npm --prefix steam-plugin run build
```

This produces `target\release\remoteplayforever.exe` and `steam-plugin\rpf-overlay.star`. Use the manual install steps above, renaming the plugin to `com.remoteplayforever.overlay.star`. To check the UI integration against your installed desktop Steam client without launching a game:

```powershell
python steam-plugin/verify_hooks.py "C:/Program Files (x86)/Steam/steamui"
```

To package both downloads, extract the [WiX 3.14.1 binaries](https://github.com/wixtoolset/wix3/releases/tag/wix3141rtm) into `tools\wix`. Place the [Millennium Windows x86_64 ZIP](https://github.com/SteamClientHomebrew/Millennium/releases/tag/v3.7.0-beta.2) under `tools`. The corresponding [MIT notice](installer/Millennium-LICENSE.md) ships with the installer.

```powershell
python installer/build_steam_overlay.py --wix tools/wix `
  --runtime tools/millennium-v3.7.0-beta.2-windows-x86_64.zip `
  --helper target/release/remoteplayforever.exe --plugin steam-plugin/rpf-overlay.star
```

The builder checks the runtime archive’s SHA-256 digest and writes the MSI, manual ZIP and `SHA256SUMS.txt` to `dist\`. To verify a download, compare its `Get-FileHash -Algorithm SHA256` result with the corresponding entry in the prerelease checksums.

## Credits and license

**Development disclosure.** Omar ([@omarkhwj](https://github.com/omarkhwj)) maintains this fork, designed the in-Steam hosting workflow, and tested it with remote guests and physical controllers. Development was AI-assisted. Codex wrote substantial portions of the Millennium integration, packaging, and documentation. The underlying RemotePlayForever project is credited separately below.

- **[KayZedd’s RemotePlayForever](https://github.com/KayZedd/remoteplayforever)** is the upstream project and the foundation of this fork. The original standalone app is available there.
- Upstream credits [m4dEngi’s RemotePlayWhatever](https://github.com/m4dEngi/RemotePlayWhatever) for the original technique and [okabeeer’s RemotePlayForge](https://github.com/okabeeer/RemotePlayForge) for session creation and Steam method resolution.
- [Project Millennium](https://github.com/SteamClientHomebrew/Millennium) provides the Steam plugin runtime. Steam and Remote Play Together are Valve trademarks. This is an independent project.

[MIT license](LICENSE).
