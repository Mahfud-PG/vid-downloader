// Bundled runtime tools. Release builds embed compressed copies of mpv, ffmpeg,
// yt-dlp, transpose.lua, the NVDA controller DLL and d3dcompiler; they are
// extracted once to %LOCALAPPDATA%\<APP_TOOLS_ROOT>\tools\mpv and reused on
// later runs. Debug builds do nothing here (tools come from devtools/).

use std::sync::mpsc::Receiver;

pub enum SetupEvent {
    Progress(f32, String),
    Done(Result<(), String>),
}

#[cfg(not(debug_assertions))]
mod imp {
    use std::fs;
    use std::io::{BufWriter, Read, Write};
    use std::path::PathBuf;
    use std::sync::mpsc::Sender;
    use std::time::{Duration, Instant};

    use flate2::read::ZlibDecoder;

    use super::SetupEvent;
    use crate::i18n;
    use crate::identity;

    struct Asset {
        name: &'static str,
        data: &'static [u8],
    }

    const REV: &str = env!("VID_TOOLS_REV");

    const ASSETS: &[Asset] = &[
        Asset {
            name: "mpv.exe",
            data: include_bytes!(concat!(env!("OUT_DIR"), "/mpv.exe.z")),
        },
        Asset {
            name: "ffmpeg.exe",
            data: include_bytes!(concat!(env!("OUT_DIR"), "/ffmpeg.exe.z")),
        },
        Asset {
            name: "yt-dlp.exe",
            data: include_bytes!(concat!(env!("OUT_DIR"), "/yt-dlp.exe.z")),
        },
        Asset {
            name: "transpose.lua",
            data: include_bytes!(concat!(env!("OUT_DIR"), "/transpose.lua.z")),
        },
        Asset {
            name: "nvdaControllerClient64.dll",
            data: include_bytes!(concat!(env!("OUT_DIR"), "/nvdaControllerClient64.dll.z")),
        },
        Asset {
            name: "d3dcompiler_43.dll",
            data: include_bytes!(concat!(env!("OUT_DIR"), "/d3dcompiler_43.dll.z")),
        },
    ];

    pub fn tools_dir() -> PathBuf {
        let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(local)
            .join(identity::APP_TOOLS_ROOT)
            .join("tools")
            .join("mpv")
    }

    fn stamp_path() -> PathBuf {
        tools_dir()
            .parent()
            .map(|p| p.join("tools-stamp.txt"))
            .unwrap_or_else(|| tools_dir().join("tools-stamp.txt"))
    }

    pub fn valid() -> bool {
        let dir = tools_dir();
        let stamp_ok = fs::read_to_string(stamp_path())
            .map(|s| s.trim() == REV)
            .unwrap_or(false);
        if !stamp_ok {
            return false;
        }
        ASSETS.iter().all(|a| {
            fs::metadata(dir.join(a.name))
                .map(|m| m.is_file() && m.len() > 0)
                .unwrap_or(false)
        })
    }

    fn raw_size(name: &str) -> u64 {
        env!("VID_TOOLS_SIZES")
            .split(',')
            .filter_map(|pair| pair.split_once('='))
            .find(|(n, _)| *n == name)
            .and_then(|(_, v)| v.parse::<u64>().ok())
            .unwrap_or(0)
    }

    pub fn ensure_with_progress(tx: &Sender<SetupEvent>, lang: &str) -> Result<(), String> {
        let dir = tools_dir();
        if valid() {
            let _ = tx.send(SetupEvent::Progress(1.0, i18n::setup_ready(lang).to_string()));
            return Ok(());
        }
        fs::create_dir_all(&dir).map_err(|e| format!("could not create the tools folder: {e}"))?;
        let total: u64 = ASSETS.iter().map(|a| raw_size(a.name)).sum();
        let mut done: u64 = 0;
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        for (idx, a) in ASSETS.iter().enumerate() {
            let final_path = dir.join(a.name);
            let tmp_path = dir.join(format!("{}.part", a.name));
            let msg = i18n::setup_extracting(
                lang,
                a.name,
                idx + 1,
                ASSETS.len(),
                if total > 0 {
                    (done * 100 / total) as u32
                } else {
                    0
                },
            );
            let _ = tx.send(SetupEvent::Progress(
                if total > 0 {
                    done as f32 / total as f32
                } else {
                    0.0
                },
                msg,
            ));
            let file = fs::File::create(&tmp_path)
                .map_err(|e| format!("could not write {}: {e}", a.name))?;
            let mut writer = BufWriter::new(file);
            let mut decoder = ZlibDecoder::new(a.data);
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                let n = decoder
                    .read(&mut buf)
                    .map_err(|e| format!("could not extract {}: {e}", a.name))?;
                if n == 0 {
                    break;
                }
                writer
                    .write_all(&buf[..n])
                    .map_err(|e| format!("could not save {}: {e}", a.name))?;
                done += n as u64;
                if last_emit.elapsed() >= Duration::from_millis(80) {
                    let frac = if total > 0 {
                        (done as f32 / total as f32).min(1.0)
                    } else {
                        0.0
                    };
                    let pct = (frac * 100.0) as u32;
                    let _ = tx.send(SetupEvent::Progress(
                        frac,
                        i18n::setup_extracting(lang, a.name, idx + 1, ASSETS.len(), pct),
                    ));
                    last_emit = Instant::now();
                }
            }
            writer
                .flush()
                .map_err(|e| format!("could not save {}: {e}", a.name))?;
            drop(writer);
            fs::rename(&tmp_path, &final_path)
                .map_err(|e| format!("could not move {}: {e}", a.name))?;
        }
        fs::write(stamp_path(), REV).map_err(|e| format!("could not write the tools stamp: {e}"))?;
        let _ = tx.send(SetupEvent::Progress(1.0, i18n::setup_ready(lang).to_string()));
        Ok(())
    }
}

pub fn tools_ready() -> bool {
    #[cfg(not(debug_assertions))]
    {
        imp::valid()
    }
    #[cfg(debug_assertions)]
    {
        true
    }
}

/// Start extracting the bundled tools on a background thread. Progress and the
/// final result arrive through the returned channel; the UI polls it every frame.
pub fn start_setup(ctx: eframe::egui::Context, lang: String) -> Receiver<SetupEvent> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        #[cfg(not(debug_assertions))]
        let result = imp::ensure_with_progress(&tx, &lang);
        #[cfg(debug_assertions)]
        let result: Result<(), String> = {
            let _ = &lang;
            Ok(())
        };
        let _ = tx.send(SetupEvent::Done(result));
        ctx.request_repaint();
    });
    rx
}

// Keep the path helper available to tests/tools checks without warnings in debug.
#[allow(dead_code)]
pub fn bundled_tools_dir() -> Option<std::path::PathBuf> {
    #[cfg(not(debug_assertions))]
    {
        Some(imp::tools_dir())
    }
    #[cfg(debug_assertions)]
    {
        None
    }
}
