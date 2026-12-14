"""Check that the overlay hooks match once and preserve Steam bundle syntax."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from urllib.request import urlopen
from zipfile import ZipFile


CDN = "https://client-update.akamai.steamstatic.com/"


def check_channel(channel: str) -> None:
    """Check each distinct Valve UI package once, even if platform builds diverge."""
    prefix = "steam_client_publicbeta_" if channel == "beta" else "steam_client_"
    checked = set()
    for platform in ("osx", "steamrt64", "linuxarm64", "win64"):
        with urlopen(CDN + prefix + platform, timeout=30) as response:
            manifest = response.read().decode("utf-8")
        version = re.search(r'"version"\s+"(\d+)"', manifest)
        package = re.search(
            r'"file"\s+"(steamui_websrc_all\.zip\.[0-9a-f]+)"\s+'
            r'"size"\s+"(\d+)"\s+"sha2"\s+"([0-9a-f]{64})"', manifest,
        )
        if not version or not package:
            raise ValueError(f"Missing UI package in {platform} {channel} manifest")
        name, size, digest = package.groups()
        print(f"{channel} {platform} build {version[1]}")
        if digest in checked:
            continue
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            archive = root / "steamui.zip"
            with urlopen(CDN + name, timeout=90) as response, archive.open("wb") as output:
                shutil.copyfileobj(response, output)
            if archive.stat().st_size != int(size) or hashlib.sha256(archive.read_bytes()).hexdigest() != digest:
                raise ValueError(f"Steam UI archive failed verification for {platform} {channel}")
            with ZipFile(archive) as bundle:
                for entry in bundle.namelist():
                    if re.fullmatch(r"steamui/(sp|chunk~[0-9a-f]+)\.js", entry):
                        bundle.extract(entry, root)
            check_directory(root / "steamui")
        checked.add(digest)


def check_window_routes(scopes: list[str]) -> None:
    """Exercise the installed client's transformed component expressions without starting Steam."""
    lookup = re.search(
        r'([\w$]+(?:\.[\w$]+)?)\.RemotePlayStore\.GetGroupForOverlayPID\((\w+)\)\?\?\1\.RemotePlayStore'
        r'\.GetGroupForHostedGameID\(String\((\w+)\.appid\)\)', scopes[5],
    )
    assert lookup, 'expected the hosted-game fallback inside the native reactive lookup'
    assert 'typeof RpfLibraryRemotePlayIcon==="function"' in scopes[1]
    body = scopes[7]
    route = re.search(
        r'classNameContent:[\w$.]+,children:\[\(0,\w+\.jsx\)\(\w+,\{\}\),'
        r'\(0,\w+\.jsx\)\((\w+),\{rpfControls:\w+\.rpfControls\}\)', body,
    )
    assert route and scopes[8].startswith(route[1] + '='), 'controls must reach the host/player section'
    assert 'title:"RemotePlayForever",children:e.rpfControls' in scopes[8]
    assert "#Settings_RemotePlay_AdvancedHostHeader" in scopes[9]
    assert re.search(r'\}\),window\.PLUGIN_LIST&&.*\.HostBitrate,\{\}\)\]\}', scopes[9])
    motion = re.search(r',(!(\w+)&&(\w+)\?\.is_host&&\3\.host\?\.steamid64===(\w+)\.playerID\.steamid)&&window\.PLUGIN_LIST', scopes[10])
    assert motion and scopes[10].index('nControllerUsedTime') < motion.start()
    subprocess.run(['node', '-e',
        'const enabled=Function(...' + json.dumps(motion.groups()[1:]) +
        ',"return !!("+' + json.dumps(motion[1]) + '+")");'
        'const assert=require("node:assert/strict");'
        'for(const quick of [false,true]) for(const hosting of [false,true]) '
        'for(const player of ["host","guest"]) assert.equal(enabled(quick,'
        '{is_host:hosting,host:{steamid64:"host"}},{playerID:{steamid:player}}),'
        '!quick && hosting && player==="host");'], check=True)
    script = """
const assert = require('node:assert/strict');
const resolve = Function(...params, 'return ' + expression);
const groups = new Map([['12345', {m_unGroupID: 1}], ['42', {m_unGroupID: 3}]]);
let pidGroup;
const steam = {RemotePlayStore: {
    GetGroupForOverlayPID: () => pidGroup,
    GetGroupForHostedGameID: id => groups.get(id)
}};
const open = appid => resolve(steam, 123, {appid})?.m_unGroupID;
assert.equal(open(12345), 1);
groups.set('12345', {m_unGroupID: 2});
assert.equal(open(12345), 2);
assert.equal(open(999), undefined);
pidGroup = groups.get('42');
assert.equal(open(12345), 3);
"""
    # A webpack store can be a member expression, which is not a valid parameter name.
    expression = lookup[0].replace(lookup[1] + ".RemotePlayStore", "store.RemotePlayStore")
    subprocess.run(['node', '-e', 'const params=' + json.dumps(["store", *lookup.groups()[1:]]) +
                    ', expression=' + json.dumps(expression) + ';' + script], check=True)


def check_directory(steam_ui: Path) -> None:
    plugin = Path(__file__).resolve().parent
    source = (plugin / 'backend/main.lua').read_text(encoding='utf-8')
    rules = re.findall(
        r'file = \[\[(.*?)\]\],\s*find = \[\[(.*?)\]\],\s*transforms = \{\{\s*'
        r'match = \[\[(.*?)\]\],\s*replace = \[\[(.*?)\]\]', source,
    )
    assert len(rules) == 11, 'expected library, overlay and Remote Play settings hooks'
    bundles = []
    for path in steam_ui.glob('*.js'):
        if not any(re.fullmatch(rule[0], path.name) for rule in rules):
            continue
        bundle = path.read_text(encoding='utf-8')
        if re.search(r'strName:["`]OverlayRemotePlayTogether["`]', bundle):
            bundles.append((path, bundle))
    assert len(bundles) == 1, f'expected one matching Steam bundle, found {len(bundles)}'
    path, bundle = bundles[0]
    patched_scopes = []
    for index, (file, find, pattern, replacement) in enumerate(rules):
        if not re.fullmatch(file, path.name):
            assert index == 0 and path.name == 'sp.js', 'only the shared icon is optional'
            patched_scopes.append('')
            continue
        assert not re.search(r'\\[1-9]', find + pattern), 'Millennium does not support regex backreferences'
        assert not re.search(r'\\[1-9][a-zA-Z0-9_]', replacement), 'separate capture references from literal text'
        scopes = list(re.finditer(find, bundle))
        assert len(scopes) == 1, f'expected one hook scope for {find}, found {len(scopes)}'
        scope = scopes[0]
        replacement = replacement.replace('#{{self}}', 'globalThis.rpfPrototype')
        patched, count = re.subn(pattern, replacement, scope.group())
        assert count == 1, f'expected one hook match, found {count} for {pattern}'
        patched_scopes.append(patched)
        bundle = bundle[:scope.start()] + patched + bundle[scope.end():]
    check_window_routes(patched_scopes)
    with tempfile.TemporaryDirectory() as temp:
        patched = Path(temp) / 'steam-hook-check.js'
        patched.write_text(bundle, encoding='utf-8')
        subprocess.run(['node', '--check', str(patched)], check=True)
    print(f'All {sum(bool(scope) for scope in patched_scopes)} overlay hooks matched once and preserved JavaScript syntax in {path.name}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("steamui", type=Path, nargs="?", help="Installed Steam UI directory")
    source.add_argument("--channel", choices=("stable", "beta"), help="Check Valve's published UI packages")
    args = parser.parse_args()
    if args.channel:
        check_channel(args.channel)
    else:
        check_directory(args.steamui)
