"""Check that the overlay hooks match once and preserve Steam bundle syntax."""
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import json


def check_window_routes(scopes: list[str]) -> None:
    """Exercise the installed client's transformed component expressions without starting Steam."""
    lookup = re.search(
        r'(\w+)\.RemotePlayStore\.GetGroupForOverlayPID\((\w+)\)\?\?\1\.RemotePlayStore'
        r'\.GetGroupForHostedGameID\(String\((\w+)\.appid\)\)', scopes[5],
    )
    assert lookup, 'expected the hosted-game fallback inside the native reactive lookup'
    body = scopes[7]
    route = re.search(
        r'classNameContent:\w+,children:\[\(0,\w+\.jsx\)\(\w+,\{\}\),'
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
const groups = new Map([['480', {m_unGroupID: 1}], ['42', {m_unGroupID: 3}]]);
let pidGroup;
const steam = {RemotePlayStore: {
    GetGroupForOverlayPID: () => pidGroup,
    GetGroupForHostedGameID: id => groups.get(id)
}};
const open = appid => resolve(steam, 123, {appid})?.m_unGroupID;
assert.equal(open(480), 1);
groups.set('480', {m_unGroupID: 2});
assert.equal(open(480), 2);
assert.equal(open(999), undefined);
pidGroup = groups.get('42');
assert.equal(open(480), 3);
"""
    subprocess.run(['node', '-e', 'const params=' + json.dumps(lookup.groups()) +
                    ', expression=' + json.dumps(lookup[0]) + ';' + script], check=True)


def main(steam_ui: Path) -> None:
    plugin = Path(__file__).resolve().parent
    source = (plugin / 'backend/main.lua').read_text(encoding='utf-8')
    rules = re.findall(
        r'find = \[\[(.*?)\]\],\s*transforms = \{\{\s*'
        r'match = \[\[(.*?)\]\],\s*replace = \[\[(.*?)\]\]', source,
    )
    assert len(rules) == 11, 'expected library, overlay and Remote Play settings hooks'
    bundles = []
    for path in steam_ui.glob('chunk~*.js'):
        bundle = path.read_text(encoding='utf-8')
        if 'strName:`OverlayRemotePlayTogether`' in bundle:
            bundles.append((path, bundle))
    assert len(bundles) == 1, f'expected one matching Steam bundle, found {len(bundles)}'
    path, bundle = bundles[0]
    patched_scopes = []
    for find, pattern, replacement in rules:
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
    print(f'All {len(rules)} overlay hooks matched once and preserved JavaScript syntax in {path.name}')


if __name__ == '__main__':
    main(Path(sys.argv[1]))
