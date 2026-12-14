local json = require("json")
local millennium = require("millennium")
local utils = require("utils")

local host_os = package.config:sub(1, 1) == "\\" and "Windows" or (utils.exec("uname -s") or ""):gsub("%s+$", "")

local actions = {
    stop = true,
    ["motion-on"] = true, ["motion-off"] = true,
}

local function read_json(path)
    local data = utils.read_file(path)
    if not data then return nil end
    local ok, decoded = pcall(json.decode, data)
    if ok and type(decoded) == "table" then return decoded end
    return nil
end

-- Keep these paths in sync with src/platform.rs and installer/install_unix.py.
local function paths()
    if host_os == "Windows" then
        local base, config = utils.getenv("LOCALAPPDATA"), utils.getenv("APPDATA")
        if not base or not config or not base:match("^[A-Za-z]:[\\/][%w _%.\\/%-]+$") then return nil end
        return base .. "\\RemotePlayForever", config .. "\\RemotePlayForever", "\\", ".exe"
    end
    local home = utils.getenv("HOME")
    if not home or home:sub(1, 1) ~= "/" then return nil end
    if host_os == "Darwin" then
        local base = home .. "/Library/Application Support/RemotePlayForever"
        return base, base, "/", ""
    end
    local function xdg(key, fallback)
        local value = utils.getenv(key)
        if value and value:sub(1, 1) == "/" then return value end
        return home .. fallback
    end
    return xdg("XDG_DATA_HOME", "/.local/share") .. "/RemotePlayForever",
        xdg("XDG_CONFIG_HOME", "/.config") .. "/RemotePlayForever", "/", ""
end

local function helper_command()
    local base, _, sep, suffix = paths()
    if not base then return nil end
    local exe = base .. sep .. "overlay" .. sep .. "remoteplayforever" .. suffix
    local helper = io.open(exe, "rb")
    if not helper then return nil end
    helper:close()
    if sep == "\\" then return '"' .. exe .. '"' end
    -- utils.exec uses a shell. Quote the entire path, including apostrophes and shell metacharacters.
    return "'" .. exe:gsub("'", "'\\''") .. "'"
end

---@ffi
---@return table
function overlay_state()
    local base, config, sep = paths()
    if not base then return {} end
    local path = base .. sep .. "steam-overlay-0" .. sep .. "state.json"
    local state = read_json(path) or {}
    if state.active and (not state.heartbeat or utils.time() - state.heartbeat > 12) then
        state = { error = "The Remote Play host stopped responding. Start Remote Play Together again." }
    end
    local config = read_json(config .. sep .. "config.json") or {}
    state.bitrate = config.stream_bitrate_mbps or 0
    state.heartbeat = nil
    return state
end

---@ffi
---@param action string
---@return table
function overlay_action(action)
    if type(action) ~= "string" then return { error = "Invalid Remote Play action." } end
    local bitrate = action:match("^bitrate%-(%d%d?%d?)$")
    if not actions[action] and (not bitrate or tonumber(bitrate) > 250) then return { error = "Invalid Remote Play action." } end
    local command = helper_command()
    if not command then return { error = "The RPF overlay helper is missing." } end
    local response, status = utils.exec(command .. ' --steam-overlay-action 0 ' .. action)
    if status == 0 then return { ok = true } end
    local decoded, details = pcall(json.decode, response or "")
    if decoded and type(details) == "table" and type(details.error) == "string" then return details end
    return { error = "The RPF overlay helper exited with code " .. tostring(status) .. "." }
end

---@ffi
---@param appid string
---@param attempt string
---@return table
function library_launch(appid, attempt)
    if type(attempt) ~= "string" or #attempt ~= 32 or not attempt:match("^%x+$") then return { error = "Invalid launch request." } end
    if type(appid) ~= "string" or not appid:match("^%d+$") or #appid > 10
        or tonumber(appid) == 0 or tonumber(appid) > 4294967295 then
        return { error = "Invalid Steam library ID." }
    end
    local command = helper_command()
    if not command then return { error = "Install the RPF helper to launch this game." } end
    local response, status = utils.exec(command .. ' --library-dispatch ' .. appid .. ' --library-attempt ' .. attempt)
    if status == 0 then return { ok = true } end
    local ok, details = pcall(json.decode, response or "")
    if ok and type(details) == "table" and type(details.error) == "string" then return details end
    return { error = "Could not start RPF. Check that the helper matches the plugin version." }
end

return {
    on_load = function() millennium.ready() end,
    patches = {
        {
            -- Only the single-scope bundle can share the toolbar icon with the Library.
            file = [[chunk~[0-9a-f]+\.js]],
            find = [[var \w+=\{\[\w+\.FriendsList\]:\{tooltipToken:`#AppOverlay_Toolbar_Friends`]],
            transforms = {{
                match = [[var (\w+)=\{\[(\w+)\.FriendsList\]:\{tooltipToken:`#AppOverlay_Toolbar_Friends`]],
                replace = [[function RpfLibraryRemotePlayIcon(){return \1[\2.RemotePlayTogether].svgicon()}var \1={[\2.FriendsList]:{tooltipToken:`#AppOverlay_Toolbar_Friends`]],
            }},
        },
        {
            file = [[(chunk~[0-9a-f]+|sp)\.js]],
            find = [[\(0,\w+\.jsx\)\([\w$]+,\{overview:\w+,strGameActionDetailsOverride:\w+,bShowingPlayBar:this\.props\.stickyheader\}\),\(0,\w+\.jsx\)\([\w$]+,\{overview:\w+,details:this\.props\.details]],
            transforms = {{
                match = [[(\(0,(\w+\.jsx)\)\([\w$]+,\{overview:(\w+),strGameActionDetailsOverride:\w+,bShowingPlayBar:this\.props\.stickyheader\}\)),]],
                replace = [[\1,window.PLUGIN_LIST&&#{{self}}?.rpfOverlay?.LibraryButton&&(0,\2)(#{{self}}.rpfOverlay.LibraryButton,{icon:typeof RpfLibraryRemotePlayIcon==="function"?RpfLibraryRemotePlayIcon:undefined,appid:\3.appid,ready:\3.local_per_client_data?.display_status===11}),]],
            }},
        },
        {
            file = [[(chunk~[0-9a-f]+|sp)\.js]],
            find = [[GetGroupsForGameID\(\w+\)\{return Array\.from\(this\.groups\)\.filter\(\w+=>\w+\.game_id===\w+\)\}]],
            transforms = {{
                match = [[(\w+\.game_id)===(\w+)]],
                replace = [[(\1===\2||Boolean(window.PLUGIN_LIST&&#{{self}}?.rpfOverlay?.isHosting(\1)&&#{{self}}.rpfOverlay.isHosting(\2)))]],
            }},
        },
        {
            file = [[(chunk~[0-9a-f]+|sp)\.js]],
            find = [[tooltipToken:["`]#AppOverlay_Toolbar_RemotePlayTogether["`],svgicon:\(\)=>\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{\}\),buttonVisible:\([\w$]+,[\w$]+\)=>!![\w$]+\?\.bRemotePlayTogether]],
            transforms = {{
                match = [[(buttonVisible:\(([\w$]+),[\w$]+\)=>!![\w$]+\?\.bRemotePlayTogether)]],
                replace = [[\1||Boolean(window.PLUGIN_LIST&&#{{self}}?.rpfOverlay?.isHosting(\2?.appid))]],
            }},
        },
        {
            file = [[(chunk~[0-9a-f]+|sp)\.js]],
            find = [[function [\w$]+\([\w$]+\)\{(?:let|const) [\w$]+=[\w$]+\(\),[\w$]+=[\w$]+(?:\.[\w$]+)?\.RemotePlayTogether,[^\r\n]{0,900}GetGroupForOverlayPID\([\w$]+\)[^{}]{0,120}\{refPopup:[\w$]+,strName:["`]OverlayRemotePlayTogether["`],updateParamsBeforeShow:[\w$]+,onClose:[\w$]+,bUseSavedDimensions:!0,children:\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{groupID:[\w$]+\}\)]],
            transforms = {{
                match = [[(function [\w$]+\(([\w$]+)\)\{(?:let|const) [\w$]+=[\w$]+\(\),[\w$]+=[\w$]+(?:\.[\w$]+)?\.RemotePlayTogether,[^\r\n]{0,900}GetGroupForOverlayPID\([\w$]+\)[^{}]{0,120}\{refPopup:[\w$]+,strName:["`]OverlayRemotePlayTogether["`],updateParamsBeforeShow:[\w$]+,onClose:[\w$]+,bUseSavedDimensions:!0,children:)(\(0,([\w$]+\.jsx)\)\(([\w$]+(?:\.[\w$]+)?),\{groupID:([\w$]+)\}\))]],
                replace = [[\1(window.PLUGIN_LIST&&#{{self}}?.rpfOverlay?.HostWindow?(0,\4)(#{{self}}.rpfOverlay.HostWindow,{native:\5,groupID:\6,appid:\2.appid}):\3)]],
            }},
        },
        {
            file = [[(chunk~[0-9a-f]+|sp)\.js]],
            find = [[function [\w$]+\([\w$]+\)\{(?:let|const) [\w$]+=[\w$]+\(\),[\w$]+=[\w$]+(?:\.[\w$]+)?\.RemotePlayTogether,[^\r\n]{0,900}?\.RemotePlayStore\.GetGroupForOverlayPID\([\w$]+\)\)\?\.m_unGroupID]],
            transforms = {{
                match = [[(function [\w$]+\(([\w$]+)\)\{(?:let|const) [\w$]+=[\w$]+\(\),[\w$]+=[\w$]+(?:\.[\w$]+)?\.RemotePlayTogether,[^\r\n]{0,900}?)([\w$]+(?:\.[\w$]+)?\.RemotePlayStore)(\.GetGroupForOverlayPID\([\w$]+\))]],
                replace = [[\1\3\4??\3.GetGroupForHostedGameID(String(\2.appid))]],
            }},
        },
        {
            file = [[(chunk~[0-9a-f]+|sp)\.js]],
            find = [[function [\w$]+\([\w$]+\)\{(?:let|const)\{groupID:[\w$]+\}=[\w$]+;return\(0,[\w$]+\.jsx\)\([\w$]+\.Provider,\{value:\{unGroupID:[\w$]+\},children:\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{\}\)\}\)\}]],
            transforms = {{
                match = [[(function [\w$]+\([\w$]+\)\{(?:let|const)\{groupID:[\w$]+\}=([\w$]+);return\(0,[\w$]+\.jsx\)\([\w$]+\.Provider,\{value:\{unGroupID:[\w$]+\},children:\(0,[\w$]+\.jsx\)\([\w$]+,)\{\}]],
                replace = [[\1{rpfControls:\2.rpfControls}]],
            }},
        },
        {
            file = [[(chunk~[0-9a-f]+|sp)\.js]],
            find = [[[\w$]+=\(\)=>\(0,[\w$]+\.jsxs\)\([\w$]+(?:\.[\w$]+)?,\{classNameContent:[\w$]+(?:\.[\w$]+)?,children:\[\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{\}\),\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{\}\),\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{showVolume:!0\}\)\]\}\)]],
            transforms = {{
                match = [[=\(\)=>(\(0,[\w$]+\.jsxs\)\([\w$]+(?:\.[\w$]+)?,\{classNameContent:[\w$]+(?:\.[\w$]+)?,children:\[\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{\}\),\(0,[\w$]+\.jsx\)\([\w$]+,)\{\}]],
                replace = [[=(e)=>\1{rpfControls:e.rpfControls}]],
            }},
        },
        {
            file = [[(chunk~[0-9a-f]+|sp)\.js]],
            find = [[[\w$]+=\(\)=>\(0,[\w$]+\.jsxs\)\([\w$]+(?:\.[\w$]+)?,\{className:[\w$]+(?:\.[\w$]+)?,children:\[\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{\}\),\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{\}\)\]\}\),[\w$]+=\(\)=>\{(?:let|const)\{hostPlayer:[\w$]+\}=[\w$]+\(\);return\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{title:(?:[\w$]+|\(0,[\w$]+\.[\w$]+\))\(["`]#RemotePlay_Host["`]\)]],
            transforms = {{
                match = [[=\(\)=>(\(0,[\w$]+\.jsxs\)\([\w$]+(?:\.[\w$]+)?,\{className:[\w$]+(?:\.[\w$]+)?,children:\[\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{\}\),\(0,([\w$]+\.jsx)\)\([\w$]+(?:\.[\w$]+)?,\{\}\))\]\}\)(,[\w$]+=\(\)=>\{(?:let|const)\{hostPlayer:[\w$]+\}=[\w$]+\(\);return\(0,[\w$]+\.jsx\)\(([\w$]+),\{title:(?:[\w$]+|\(0,[\w$]+\.[\w$]+\))\(["`]#RemotePlay_Host["`]\))]],
                replace = [[=(e)=>\1,e.rpfControls&&(0,\2)(\4,{title:"RemotePlayForever",children:e.rpfControls})]})\3]],
            }},
        },
        {
            file = [[(chunk~[0-9a-f]+|sp)\.js]],
            find = [[label:(?:[\w$]+|\(0,[\w$]+\.[\w$]+\))\(["`]#Settings_RemotePlay_AdvancedHostHeader["`]\),children:\[[^\r\n]{0,1000}?\.bRemotePlayServerConfigEnabled&&\(0,[\w$]+\.jsx\)\([\w$]+(?:\.[\w$]+)?,\{id:[\w$]+\}\)\]\}]],
            transforms = {{
                match = [[(\.bRemotePlayServerConfigEnabled&&\(0,([\w$]+\.jsx)\)\([\w$]+(?:\.[\w$]+)?,\{id:[\w$]+\}\))\]\}]],
                replace = [[\1,window.PLUGIN_LIST&&#{{self}}?.rpfOverlay?.HostBitrate&&(0,\2)(#{{self}}.rpfOverlay.HostBitrate,{})]}]],
            }},
        },
        {
            file = [[(chunk~[0-9a-f]+|sp)\.js]],
            find = [[(?:let|const)\{unGroupID:[\w$]+\}=[\w$]+\(\),[\w$]+=[\w$]+(?:\.[\w$]+)?\.RemotePlayStore\.GetGroup\([\w$]+\),\{player:[\w$]+,quickaccess:[\w$]+\}=[\w$]+,\{fnToggleKeyboard:[^\r\n]{0,1000}?\.nControllerUsedTime,quickaccess:[\w$]+\},`\$\{[\w$]+\}_\$\{[\w$]+\}`\)\)]],
            transforms = {{
                match = [[((?:let|const)\{unGroupID:([\w$]+)\}=[\w$]+\(\),([\w$]+)=[\w$]+(?:\.[\w$]+)?\.RemotePlayStore\.GetGroup\([\w$]+\),\{player:([\w$]+),quickaccess:([\w$]+)\}=[^\r\n]{0,1000}?\.map\(\([\w$]+,[\w$]+\)=>\(0,([\w$]+\.jsx)\)[^\r\n]{0,360}?\},`\$\{[\w$]+\}_\$\{[\w$]+\}`\)\))]],
                replace = [[\1,!\5&&\3?.is_host&&\3.host?.steamid64===\4.playerID.steamid&&window.PLUGIN_LIST&&#{{self}}?.rpfOverlay?.HostMotion&&(0,\6)(#{{self}}.rpfOverlay.HostMotion,{groupID:\2})]],
            }},
        },
    },
}
