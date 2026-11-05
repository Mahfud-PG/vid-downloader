local pitch = 0

-- Load NVDA Controller client if available for speech
local ffi_ok, ffi = pcall(require, "ffi")
local nvda = nil
if ffi_ok then
    pcall(function()
        ffi.cdef[[
            int nvdaController_testIfRunning(void);
            int nvdaController_speakText(const wchar_t* text);
        ]]
        -- Look next to script or in mpv directory
        local mpv_dir = mp.get_script_directory() .. "/../"
        local candidates = {
            "nvdaControllerClient64.dll",
            mpv_dir .. "nvdaControllerClient64.dll",
            "E:/antigravity/vid downloader/tools/mpv/nvdaControllerClient64.dll",
            "D:/projek hermes/superior access/nvdaControllerClient64.dll"
        }
        for _, path in ipairs(candidates) do
            local ok, lib = pcall(ffi.load, path)
            if ok and lib then
                nvda = lib
                break
            end
        end
    end)
end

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
    -- OSD on screen
    mp.osd_message(text, 2)
    -- NVDA speech
    if nvda then
        pcall(function()
            if nvda.nvdaController_testIfRunning() == 0 then
                nvda.nvdaController_speakText(to_wchar(text))
            end
        end)
    end
end

local function apply_pitch()
    local scale = 2 ^ (pitch / 12)
    local msg = ""
    if pitch == 0 then
        mp.set_property("af", "")
        msg = "Transpose Normal 0"
    else
        local sign = pitch > 0 and "+" or ""
        mp.command(string.format("af set rubberband=pitch-scale=%.6f", scale))
        if pitch > 0 then
            msg = string.format("Transpose Naik %d", pitch)
        else
            msg = string.format("Transpose Turun %d", math.abs(pitch))
        end
    end
    speak(msg)
end

mp.add_key_binding("1", "pitch_down", function()
    if pitch > -12 then
        pitch = pitch - 1
        apply_pitch()
    end
end)

mp.add_key_binding("2", "pitch_reset", function()
    pitch = 0
    apply_pitch()
end)

mp.add_key_binding("3", "pitch_up", function()
    if pitch < 12 then
        pitch = pitch + 1
        apply_pitch()
    end
end)

-- Volume: Panah Atas / Bawah (Naik / Turunkan volume)
mp.add_key_binding("UP", "vol_up", function()
    local vol = mp.get_property_number("volume", 100)
    vol = math.min(100, vol + 5)
    mp.set_property_number("volume", vol)
    speak(string.format("Volume %d%%", math.floor(vol)))
end)

mp.add_key_binding("DOWN", "vol_down", function()
    local vol = mp.get_property_number("volume", 100)
    vol = math.max(0, vol - 5)
    mp.set_property_number("volume", vol)
    speak(string.format("Volume %d%%", math.floor(vol)))
end)

-- Navigasi Waktu: Panah Kanan / Kiri (Maju / Mundur 5 detik)
mp.add_key_binding("RIGHT", "seek_fwd", function()
    mp.command("seek 5")
    local pos = mp.get_property_number("time-pos", 0)
    local min = math.floor(pos / 60)
    local sec = math.floor(pos % 60)
    mp.osd_message(string.format("Maju 5 dtk (%02d:%02d)", min, sec), 1)
end)

mp.add_key_binding("LEFT", "seek_back", function()
    mp.command("seek -5")
    local pos = mp.get_property_number("time-pos", 0)
    local min = math.floor(pos / 60)
    local sec = math.floor(pos % 60)
    mp.osd_message(string.format("Mundur 5 dtk (%02d:%02d)", min, sec), 1)
end)

-- Putar / Jeda: Spasi
mp.add_key_binding("SPACE", "toggle_pause", function()
    local paused = mp.get_property_bool("pause", false)
    mp.set_property_bool("pause", not paused)
    if not paused then
        speak("Jeda")
    else
        speak("Putar")
    end
end)

-- Tutup Pemutar: Esc atau Q
mp.add_key_binding("ESC", "quit_player_esc", function()
    mp.command("quit")
end)

mp.add_key_binding("q", "quit_player_q", function()
    mp.command("quit")
end)

-- Shortcuts: S (Slow 0.5x), D (Normal 1.0x), F (Fast 2.0x)
mp.add_key_binding("s", "speed_slow", function()
    mp.set_property_number("speed", 0.5)
    speak("Lambat 0.5x")
end)

mp.add_key_binding("d", "speed_normal", function()
    mp.set_property_number("speed", 1.0)
    speak("Normal 1.0x")
end)

mp.add_key_binding("f", "speed_fast", function()
    mp.set_property_number("speed", 2.0)
    speak("Cepat 2.0x")
end)

-- A-B Loop
mp.add_key_binding("[", "ab_loop_a", function()
    mp.command("ab-loop")
    speak("Loop A disetel")
end)

mp.add_key_binding("]", "ab_loop_b", function()
    mp.command("ab-loop")
    speak("Loop A-B aktif")
end)

mp.add_key_binding("\\", "ab_loop_clear", function()
    mp.set_property("ab-loop-a", "no")
    mp.set_property("ab-loop-b", "no")
    speak("Loop batal")
end)

-- Repeat toggle
mp.add_key_binding("r", "repeat_toggle", function()
    local cur = mp.get_property("loop-file")
    if cur == "inf" then
        mp.set_property("loop-file", "no")
        speak("Ulangi lagu: Mati")
    else
        mp.set_property("loop-file", "inf")
        speak("Ulangi lagu: Aktif")
    end
end)

-- Next/Prev Playlist items
mp.add_key_binding("g", "playlist_next", function()
    mp.commandv("playlist-next", "force")
    speak("Lagu selanjutnya")
end)

mp.add_key_binding("a", "playlist_prev", function()
    mp.commandv("playlist-prev", "force")
    speak("Lagu sebelumnya")
end)
