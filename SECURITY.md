# Security

Report a suspected vulnerability privately to the fork maintainer through [GitHub private vulnerability reporting](https://github.com/omarkhwj/remoteplayforever/security/advisories/new). Include the prerelease tag, Windows version, Steam update channel, Millennium version, and the smallest reproduction you can share. Remove Steam account identifiers, invitation links, and tokens from logs or screenshots.

## What runs on the host

The plugin runs inside the Steam client. A native Windows helper starts hosting sessions and applies the configured session overrides. Steam handles streaming and guest input. Desktop capture can expose other windows when the game loses focus. Optional motion forwarding sends controller data to a Cemuhook UDP receiver, on loopback by default.

## Verify a preview download

Download the installer or manual ZIP and the matching `SHA256SUMS.txt` from the [fork’s releases](https://github.com/omarkhwj/remoteplayforever/releases). In PowerShell, run `Get-FileHash -Algorithm SHA256 -LiteralPath <path-to-download>` with the path to your file. Compare the full hash with the entry for that exact filename before installing. The preview installer is unsigned.
