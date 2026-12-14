#!/usr/bin/env python3
"""Install the matching helper and .star plugin for the current desktop user (no sudo)."""
import argparse
import os
from pathlib import Path
import shutil
import sys


def destinations():
    home = Path.home()
    if sys.platform == 'darwin':
        base = home / 'Library/Application Support'
        return base / 'RemotePlayForever/overlay', base / 'Millennium/plugins'
    if sys.platform.startswith('linux'):
        data = Path(os.environ.get('XDG_DATA_HOME', ''))
        if not data.is_absolute():
            data = home / '.local/share'
        return data / 'RemotePlayForever/overlay', data / 'millennium/plugins'
    raise SystemExit('Use the MSI installer on Windows.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--helper', type=Path, default=Path('target/release/remoteplayforever'))
    parser.add_argument('--plugin', type=Path, default=Path('steam-plugin/rpf-overlay.star'))
    parser.add_argument('--plugins-dir', type=Path, help='Override Millennium plugin directory')
    parser.add_argument('--dry-run', action='store_true')
    args = parser.parse_args()
    helper_dir, plugins_dir = destinations()
    plugins_dir = args.plugins_dir or plugins_dir
    if not plugins_dir.is_dir():
        parser.error(f'Millennium plugin directory is missing: {plugins_dir}. Install Millennium first, or pass --plugins-dir.')
    sources = [(args.helper, helper_dir / 'remoteplayforever'),
               (args.plugin, plugins_dir / 'com.remoteplayforever.overlay.star')]
    for source, dest in sources:
        if not source.is_file():
            parser.error(f'Missing build artifact: {source}')
        print(f'{source} -> {dest}')
    if args.dry_run:
        return
    helper_dir.mkdir(parents=True, exist_ok=True)
    for source, dest in sources:
        # Replace atomically, so an interrupted upgrade never leaves a partial helper/plugin.
        temp = dest.with_suffix('.tmp')
        shutil.copyfile(source, temp)
        temp.chmod(0o755 if dest.name == 'remoteplayforever' else 0o644)
        temp.replace(dest)
    print('Installed. Restart Steam and enable RemotePlayForever Overlay in Millennium.')


if __name__ == '__main__':
    main()
