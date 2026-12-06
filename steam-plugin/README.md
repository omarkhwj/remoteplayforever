# RemotePlayForever for the Steam library and overlay

On a locally launchable game's desktop Library page, click the screen icon beside **Play**
to **Launch with Remote Play Together**. RPF runs in the background. Open **Shift+Tab → Remote Play Together**
to invite friends, create a guest link, and manage players in Steam's own window.
Set **RPT host bitrate per guest** under **Steam → Settings → Remote Play** and click **Save**.
This is the supported path in the prerelease because the in-game bitrate control is unreliable.
Set the limit to 0 to use Steam's default. The **Motion** checkbox on the host's
input row controls motion forwarding for all guests in the current RPF session.

Installed Steam games launch through Steam with their own AppID. Windows executable shortcuts
use Spacewar (480) for hosting, with the executable, arguments and working directory from the
signed-in user's shortcut. Desktop capture can show other windows if the game loses focus.
Regular Play uses the shortcut as configured in Steam.

### Windows preview installation

Close Steam, run the **RemotePlayForever for Steam** x64 MSI, reopen Steam, and enable
**RemotePlayForever Overlay** in Millennium if needed. The MSI includes the plugin, its native
background helper, and Millennium v3.7.0-beta.2. It reuses an existing Millennium installation
and leaves the shared runtime installed when you uninstall RPF through Windows Settings.
The helper is installed for the current Windows user. The preview plugin is a development
package. First launch on a clean, stock Steam installation still needs verification.

### Building

This prototype uses Millennium Starlight. Build the helper with Cargo and put the Windows
release executable at `%LOCALAPPDATA%\RemotePlayForever\overlay\remoteplayforever.exe`.
From this directory, `npm ci` and `npm run build` produce the development package
`rpf-overlay.star`. Install the matching package in Millennium. Run
`python verify_hooks.py "C:/Program Files (x86)/Steam/steamui"` to check the library and
overlay hooks against the installed Steam bundle.

From the repository root, run `python installer/build_steam_overlay.py --help` for the MSI
build inputs. Supply WiX 3.14.1, the official Millennium v3.7.0-beta.2 Windows x86_64 ZIP
and its MIT license, the built helper, and the plugin package. The builder verifies the
runtime archive digest and writes a self-contained MSI to `dist/`.

## macOS and Linux

The backend resolves native helper/configuration paths on Windows, macOS, and Linux. See [Unix hosts](../docs/unix-hosts.md) for build, installation, and validation status. The `.star` archive is portable; the pinned Starlight compiler must run on Linux or Windows.
