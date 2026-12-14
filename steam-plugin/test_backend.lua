-- Contract tests for path resolution, shell quoting, and the backend action allowlist.
local original_config, original_open = package.config, io.open
local function scenario(os_name, env, expected_root, sep, suffix)
    local commands, files = {}, {}
    package.config = os_name == 'Windows' and '\\\n;\n?\n!\n-' or '/\n;\n?\n!\n-'
    package.loaded.json = { decode = function() return {} end }
    package.loaded.millennium = { ready = function() end }
    package.loaded.utils = {
        getenv = function(key) return env[key] end,
        read_file = function(path) files[#files + 1] = path; return nil end,
        time = function() return 100 end,
        exec = function(command)
            if command == 'uname -s' then return os_name .. '\n', 0 end
            commands[#commands + 1] = command
            return '{}', 0
        end,
    }
    io.open = function(path)
        assert(path == expected_root .. sep .. 'overlay' .. sep .. 'remoteplayforever' .. suffix, path)
        return { close = function() end }
    end
    dofile('steam-plugin/backend/main.lua')
    assert(overlay_action('stop').ok)
    local attempt = string.rep('a', 32)
    assert(library_launch('12345', attempt).ok)
    local helper = expected_root .. sep .. 'overlay' .. sep .. 'remoteplayforever' .. suffix
    local quoted = os_name == 'Windows' and ('"' .. helper .. '"') or ("'" .. helper:gsub("'", "'\\''") .. "'")
    assert(commands[1] == quoted .. ' --steam-overlay-action 0 stop', commands[1])
    assert(commands[2] == quoted .. ' --library-dispatch 12345 --library-attempt ' .. attempt, commands[2])
    local count = #commands
    for _, action in ipairs({'stop;id', 'bitrate-251', 'bitrate-1$(id)', 'start-desktop', ''}) do
        assert(overlay_action(action).error)
    end
    for _, id in ipairs({'0', '4294967296', '12345;id', '-1'}) do assert(library_launch(id, attempt).error) end
    assert(library_launch('12345', 'bad').error)
    assert(#commands == count)
    overlay_state()
    assert(files[1] == expected_root .. sep .. 'steam-overlay-0' .. sep .. 'state.json', files[1])
end
scenario('Windows', {LOCALAPPDATA = 'C:\\Users\\Host\\AppData\\Local', APPDATA = 'C:\\Users\\Host\\AppData\\Roaming'},
    'C:\\Users\\Host\\AppData\\Local\\RemotePlayForever', '\\', '.exe')
scenario('Darwin', {HOME = "/Users/host's $(touch nope)"}, "/Users/host's $(touch nope)/Library/Application Support/RemotePlayForever", '/', '')
scenario('Linux', {HOME = '/home/host'}, '/home/host/.local/share/RemotePlayForever', '/', '')
scenario('Linux', {HOME = '/home/host', XDG_DATA_HOME = '/custom data', XDG_CONFIG_HOME = '/custom config'}, '/custom data/RemotePlayForever', '/', '')
scenario('Linux', {HOME = '/home/host', XDG_DATA_HOME = 'relative'}, '/home/host/.local/share/RemotePlayForever', '/', '')
package.config, io.open = original_config, original_open
print('Backend path, quoting, and validation tests passed (Windows, macOS, Linux).')
