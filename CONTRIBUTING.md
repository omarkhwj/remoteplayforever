# Contributing to RemotePlayForever for Steam

This fork maintains the Steam Library and overlay integration built on [KayZedd’s RemotePlayForever](https://github.com/KayZedd/remoteplayforever). Open issues and pull requests for the plugin, helper integration, and installer [in this fork](https://github.com/omarkhwj/remoteplayforever). For security issues, follow the [private reporting instructions](SECURITY.md).

## Report a compatibility issue

Include the preview tag or commit, host OS/CPU and Millennium versions, Steam client channel, and whether you launched a Steam game or a non-Steam shortcut. Describe how the guest joined, what you expected, and what happened. For controller or motion issues, include the controller model and Steam Input layout. Redact account names, avatars, and invite links from screenshots and logs.

## Test a change

For native macOS/Linux builds and the guest-session acceptance check, see [Unix hosts](docs/unix-hosts.md). Run `lua steam-plugin/test_backend.lua` for backend path, quoting, and action validation. Build the portable plugin archive on Linux or Windows.

Follow the [build instructions](README.md#build-from-source) for the Windows helper and Millennium plugin. Run the checks that cover your change and include their results in your pull request.

```powershell
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
npm --prefix steam-plugin ci
npm --prefix steam-plugin run build
```

For Library or overlay changes, describe the host and guest behavior you tested, including the Steam client channel. Distinguish checks you ran locally from sessions you tested with a connected guest. Disclose AI assistance when preparing a Millennium submission.
