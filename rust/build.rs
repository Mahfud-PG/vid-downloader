// Build script: bundles the runtime tools into the release exe as compressed
// blobs. Debug builds skip this entirely (they keep using devtools/ or the
// Python app's tools folder).
//
// Sources can be overridden with environment variables:
//   VID_PKG_MPV, VID_PKG_FFMPEG, VID_PKG_YTDLP, VID_PKG_LUA,
//   VID_PKG_NVDA, VID_PKG_D3D

use std::env;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

fn first_existing(cands: &[PathBuf]) -> Option<PathBuf> {
    cands.iter().find(|p| p.is_file()).cloned()
}

fn find_imageio_ffmpeg() -> Option<PathBuf> {
    let appdata = env::var("APPDATA").ok()?;
    let pyroot = Path::new(&appdata).join("Python");
    let rd = std::fs::read_dir(pyroot).ok()?;
    for entry in rd.flatten() {
        let bin = entry
            .path()
            .join("site-packages")
            .join("imageio_ffmpeg")
            .join("binaries");
        if let Ok(rd2) = std::fs::read_dir(&bin) {
            for f in rd2.flatten() {
                let name = f.file_name().to_string_lossy().to_lowercase();
                if name.starts_with("ffmpeg") && name.ends_with(".exe") && f.path().is_file() {
                    return Some(f.path());
                }
            }
        }
    }
    None
}

fn resolve(env_name: &str, cands: &[PathBuf], label: &str) -> PathBuf {
    if let Ok(v) = env::var(env_name) {
        let p = PathBuf::from(v);
        if p.is_file() {
            return p;
        }
        panic!("{env_name} points to a missing file: {}", p.display());
    }
    match first_existing(cands) {
        Some(p) => p,
        None => panic!("Cannot find {label} to bundle; set {env_name}"),
    }
}

fn compress(input: &Path, out: &mut PathBuf, hash: &mut u64) -> u64 {
    let mut fin = File::open(input).unwrap_or_else(|e| panic!("open {}: {e}", input.display()));
    let mut fout = File::create(&*out).unwrap_or_else(|e| panic!("create {}: {e}", out.display()));
    let mut enc = flate2::write::ZlibEncoder::new(&mut fout, flate2::Compression::new(6));
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    let mut total = 0u64;
    loop {
        let n = fin.read(&mut buf).expect("read");
        if n == 0 {
            break;
        }
        for b in &buf[..n] {
            *hash ^= *b as u64;
            *hash = hash.wrapping_mul(0x100000001b3);
        }
        enc.write_all(&buf[..n]).expect("compress");
        total += n as u64;
    }
    enc.finish().expect("finish compression");
    total
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // The application icon is embedded into the exe (Explorer, taskbar, Alt+Tab).
    // Both debug and release builds get it; rc.exe runs with cwd = assets/, so
    // app.rc can name icon.ico directly.
    if env::var("CARGO_CFG_TARGET_OS").ok().as_deref() == Some("windows") {
        println!("cargo:rerun-if-changed=assets/app.rc");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        embed_resource::compile("assets/app.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
    // Only the release build embeds tools; debug builds stay fast and use
    // local development paths.
    if env::var("PROFILE").ok().as_deref() != Some("release") {
        return;
    }

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let legacy_mpv = PathBuf::from(r"E:\antigravity\vid downloader\tools\mpv");
    let devtools = manifest.join("devtools");

    let mpv = resolve(
        "VID_PKG_MPV",
        &[legacy_mpv.join("mpv.exe"), manifest.join("tools").join("mpv").join("mpv.exe")],
        "mpv.exe",
    );
    let d3d = resolve(
        "VID_PKG_D3D",
        &[legacy_mpv.join("d3dcompiler_43.dll")],
        "d3dcompiler_43.dll",
    );
    let ytdlp = resolve(
        "VID_PKG_YTDLP",
        &[devtools.join("yt-dlp.exe"), legacy_mpv.join("yt-dlp.exe")],
        "yt-dlp.exe",
    );
    let lua = resolve(
        "VID_PKG_LUA",
        &[devtools.join("transpose.lua"), legacy_mpv.join("scripts").join("transpose.lua")],
        "transpose.lua",
    );
    let nvda = resolve(
        "VID_PKG_NVDA",
        &[
            devtools.join("nvdaControllerClient64.dll"),
            legacy_mpv.join("nvdaControllerClient64.dll"),
        ],
        "nvdaControllerClient64.dll",
    );
    let mut ff_cands = vec![legacy_mpv.join("ffmpeg.exe"), manifest.join("devtools").join("ffmpeg.exe")];
    if let Some(p) = find_imageio_ffmpeg() {
        ff_cands.insert(0, p);
    }
    let ffmpeg = resolve("VID_PKG_FFMPEG", &ff_cands, "ffmpeg.exe");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let assets: [(&str, &Path); 6] = [
        ("mpv.exe", &mpv),
        ("ffmpeg.exe", &ffmpeg),
        ("yt-dlp.exe", &ytdlp),
        ("transpose.lua", &lua),
        ("nvdaControllerClient64.dll", &nvda),
        ("d3dcompiler_43.dll", &d3d),
    ];
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut total_raw = 0u64;
    let mut sizes: Vec<String> = Vec::new();
    for (name, path) in assets {
        println!("cargo:rerun-if-changed={}", path.display());
        let mut out = out_dir.join(format!("{name}.z"));
        let n = compress(path, &mut out, &mut hash);
        total_raw += n;
        sizes.push(format!("{name}={n}"));
        println!(
            "cargo:warning=bundling {name}: {:.1} MB -> {:.1} MB",
            n as f64 / 1048576.0,
            out.metadata().map(|m| m.len()).unwrap_or(0) as f64 / 1048576.0
        );
    }
    println!("cargo:warning=bundled tools raw total {:.1} MB", total_raw as f64 / 1048576.0);
    println!("cargo:rustc-env=VID_TOOLS_REV={hash:016x}");
    println!("cargo:rustc-env=VID_TOOLS_SIZES={}", sizes.join(","));
}
