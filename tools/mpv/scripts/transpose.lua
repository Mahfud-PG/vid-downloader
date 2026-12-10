-- Vid Downloader / PC Player: transpose + NVDA announcements (Indonesian / English).
-- Single binding source: this file only. Launch with --load-scripts=no --script=<this file>.

local pitch = 0

local lang = (mp.get_opt("vd-lang") or "id"):lower()
if lang ~= "en" then lang = "id" end

local TEXT = {
    id = {
        play = "Putar", pause = "Jeda",
        volume = "Volume %d persen",
        seek_fwd = "Maju 5 detik, posisi %s",
        seek_back = "Mundur 5 detik, posisi %s",
        slow = "Lambat, setengah kali", normal_speed = "Kecepatan normal", fast = "Cepat, dua kali",
        tr_normal = "Transpose normal", tr_up = "Transpose naik %d", tr_down = "Transpose turun %d",
        loop_a = "Titik A loop disetel, posisi %s", loop_ab = "Loop A dan B aktif", loop_clear = "Loop dibatalkan",
        repeat_on = "Ulangi lagu aktif", repeat_off = "Ulangi lagu mati",
        next = "Lagu berikutnya. %s", prev = "Lagu sebelumnya. %s",
        no_next = "Tidak ada lagu berikutnya", no_prev = "Tidak ada lagu sebelumnya",
        track = "Lagu %d dari %d: %s", track_no_title = "Lagu %d dari %d", track_plain = "Lagu",
        closing = "Menutup pemutar",
        help = "Spasi putar jeda. Panah atas bawah volume. Panah kanan kiri maju mundur. "
            .. "G lagu berikutnya, A sebelumnya. S lambat, D normal, F cepat. "
            .. "Angka 1 2 3 transpose. R ulangi. Kurung siku loop. Q tutup.",
    },
    en = {
        play = "Playing", pause = "Paused",
        volume = "Volume %d percent",
        seek_fwd = "Forward 5 seconds, position %s",
        seek_back = "Back 5 seconds, position %s",
        slow = "Slow, half speed", normal_speed = "Normal speed", fast = "Fast, double speed",
        tr_normal = "Transpose normal", tr_up = "Transpose up %d", tr_down = "Transpose down %d",
        loop_a = "Loop point A set, position %s", loop_ab = "A-B loop active", loop_clear = "Loop cleared",
        repeat_on = "Repeat track on", repeat_off = "Repeat track off",
        next = "Next track. %s", prev = "Previous track. %s",
        no_next = "No next track", no_prev = "No previous track",
        track = "Track %d of %d: %s", track_no_title = "Track %d of %d", track_plain = "Track",
        closing = "Closing player",
        help = "Space play pause. Up and down volume. Left and right seek. "
            .. "G next track, A previous. S slow, D normal, F fast. "
            .. "1 2 3 transpose. R repeat. Brackets loop. Q close.",
    },
}

local function t(key, ...)
    local table_for_lang = TEXT[lang] or TEXT.id
    local value = table_for_lang[key] or TEXT.id[key] or key
    if select("#", ...) > 0 then
        return string.format(value, ...)
    end
    return value
end

local log_path = os.getenv("VD_MPV_LOG")
local function log(msg)
    if not log_path then return end
    local f = io.open(log_path, "a")
    if f then
        f:write(os.date("%Y-%m-%d %H:%M:%S "), msg, "\n")
        f:close()
    end
end

local ffi_ok, ffi = pcall(require, "ffi")
local nvda = nil
local nvda_path = nil

if ffi_ok then
    pcall(function()
        ffi.cdef[[
            int nvdaController_testIfRunning(void);
            int nvdaController_speakText(const wchar_t* text);
        ]]
        local script_dir = mp.get_script_directory() or "."
        local mpv_dir = script_dir:gsub("[/\\]scripts$", "")
        local candidates = {
            mpv_dir .. "/nvdaControllerClient64.dll",
            script_dir .. "/../nvdaControllerClient64.dll",
            "nvdaControllerClient64.dll",
        }
        for _, path in ipairs(candidates) do
            local ok, lib = pcall(ffi.load, path)
            if ok and lib then
                nvda = lib
                nvda_path = path
                break
            end
        end
    end)
end

log(string.format("init lang=%s ffi=%s nvda=%s", lang, tostring(ffi_ok), tostring(nvda_path)))

-- Repeat (R) is user state: it must survive track changes and player restarts
-- until the user toggles it. mpv's loop-file is per-file, so the value is
-- re-applied on every file-loaded event, and mirrored to a small state file.
local state_path = mp.get_opt("vd-state")
if not state_path or state_path == "" then
    local appdata = os.getenv("APPDATA")
    if appdata then
        state_path = appdata .. "\\VidDownloader\\player_state.txt"
    end
end

local repeat_on = false

local function load_state()
    if not state_path then return end
    local file = io.open(state_path, "r")
    if not file then
        log("state: belum ada " .. state_path)
        return
    end
    local content = file:read("*a") or ""
    file:close()
    repeat_on = content:match("repeat%s*=%s*(%d)") == "1"
    log(string.format("state: load repeat=%s path=%s", tostring(repeat_on), state_path))
end

local function save_state()
    if not state_path then return end
    local file = io.open(state_path, "w")
    if not file then
        log("state: gagal simpan " .. state_path)
        return
    end
    file:write(string.format("repeat=%d\n", repeat_on and 1 or 0))
    file:close()
    log(string.format("state: simpan repeat=%s", tostring(repeat_on)))
end

local function apply_repeat()
    mp.set_property("loop-file", repeat_on and "inf" or "no")
end

local function set_repeat(value)
    repeat_on = value
    apply_repeat()
    save_state()
end

load_state()
apply_repeat()
mp.register_event("file-loaded", apply_repeat)

local function to_wchar(str)
    local len = #str
    local buf = ffi.new("wchar_t[?]", len + 1)
    for i = 1, len do
        buf[i - 1] = str:byte(i)
    end
    buf[len] = 0
    return buf
end

local function speak(text)
    mp.osd_message(text, 2)
    log("speak: " .. text)
    if nvda then
        local ok, result = pcall(function()
            if nvda.nvdaController_testIfRunning() == 0 then
                return nvda.nvdaController_speakText(to_wchar(text))
            end
            return -2
        end)
        log(string.format("  nvda ok=%s result=%s", tostring(ok), tostring(result)))
    end
end

local function guarded(fn)
    return function()
        local ok, err = pcall(fn)
        if not ok then
            log("error: " .. tostring(err))
        end
    end
end

local function time_label()
    local pos = mp.get_property_number("time-pos", 0) or 0
    return string.format("%02d:%02d", math.floor(pos / 60), math.floor(pos % 60))
end

local function track_label()
    local index = mp.get_property_number("playlist-pos", -1)
    local count = mp.get_property_number("playlist-count", 0)
    local title = mp.get_property("media-title") or ""
    title = title:gsub("%s+$", "")
    if index and index >= 0 and count and count > 0 then
        if title ~= "" then
            return t("track", index + 1, count, title)
        end
        return t("track_no_title", index + 1, count)
    end
    return title ~= "" and title or t("track_plain")
end

local function apply_pitch()
    if pitch == 0 then
        mp.set_property("af", "")
        speak(t("tr_normal"))
    else
        local scale = 2 ^ (pitch / 12)
        mp.command(string.format("af set rubberband=pitch-scale=%.6f", scale))
        if pitch > 0 then
            speak(t("tr_up", pitch))
        else
            speak(t("tr_down", math.abs(pitch)))
        end
    end
end

mp.add_key_binding("1", "pitch_down", guarded(function()
    if pitch > -12 then pitch = pitch - 1 end
    apply_pitch()
end))

mp.add_key_binding("2", "pitch_reset", guarded(function()
    pitch = 0
    apply_pitch()
end))

mp.add_key_binding("3", "pitch_up", guarded(function()
    if pitch < 12 then pitch = pitch + 1 end
    apply_pitch()
end))

mp.add_key_binding("UP", "vol_up", guarded(function()
    local vol = mp.get_property_number("volume", 100) or 100
    vol = math.min(100, vol + 5)
    mp.set_property_number("volume", vol)
    speak(t("volume", math.floor(vol)))
end))

mp.add_key_binding("DOWN", "vol_down", guarded(function()
    local vol = mp.get_property_number("volume", 100) or 100
    vol = math.max(0, vol - 5)
    mp.set_property_number("volume", vol)
    speak(t("volume", math.floor(vol)))
end))

mp.add_key_binding("RIGHT", "seek_fwd", guarded(function()
    mp.command("seek 5")
    speak(t("seek_fwd", time_label()))
end))

mp.add_key_binding("LEFT", "seek_back", guarded(function()
    mp.command("seek -5")
    speak(t("seek_back", time_label()))
end))

mp.add_key_binding("SPACE", "toggle_pause", guarded(function()
    local paused = mp.get_property_bool("pause", false)
    mp.set_property_bool("pause", not paused)
    speak(paused and t("play") or t("pause"))
end))

mp.add_key_binding("ESC", "quit_player_esc", guarded(function()
    speak(t("closing"))
    mp.command("quit")
end))

mp.add_key_binding("q", "quit_player_q", guarded(function()
    speak(t("closing"))
    mp.command("quit")
end))

mp.add_key_binding("s", "speed_slow", guarded(function()
    mp.set_property_number("speed", 0.5)
    speak(t("slow"))
end))

mp.add_key_binding("d", "speed_normal", guarded(function()
    mp.set_property_number("speed", 1.0)
    speak(t("normal_speed"))
end))

mp.add_key_binding("f", "speed_fast", guarded(function()
    mp.set_property_number("speed", 2.0)
    speak(t("fast"))
end))

mp.add_key_binding("[", "ab_loop_a", guarded(function()
    mp.command("ab-loop")
    speak(t("loop_a", time_label()))
end))

mp.add_key_binding("]", "ab_loop_b", guarded(function()
    mp.command("ab-loop")
    speak(t("loop_ab"))
end))

mp.add_key_binding("\\", "ab_loop_clear", guarded(function()
    mp.set_property("ab-loop-a", "no")
    mp.set_property("ab-loop-b", "no")
    speak(t("loop_clear"))
end))

mp.add_key_binding("r", "repeat_toggle", guarded(function()
    if repeat_on then
        set_repeat(false)
        speak(t("repeat_off"))
    else
        set_repeat(true)
        speak(t("repeat_on"))
    end
end))

mp.add_key_binding("g", "playlist_next", guarded(function()
    local count = mp.get_property_number("playlist-count", 0) or 0
    if count <= 1 then
        speak(t("no_next"))
        return
    end
    mp.commandv("playlist-next", "force")
    speak(t("next", track_label()))
end))

mp.add_key_binding("a", "playlist_prev", guarded(function()
    local count = mp.get_property_number("playlist-count", 0) or 0
    if count <= 1 then
        speak(t("no_prev"))
        return
    end
    mp.commandv("playlist-prev", "force")
    speak(t("prev", track_label()))
end))

mp.add_key_binding("h", "shortcut_help", guarded(function()
    speak(t("help"))
end))
