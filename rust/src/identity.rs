// Identity constants for the app. The name was decided 1 Jan 2027: "Vid-Access".

pub const APP_DISPLAY_NAME: &str = "Vid-Access";
pub const APP_VERSION: &str = "2.0.0";
/// File name of the released program (and the name shown on the desktop).
pub const APP_EXE_NAME: &str = "Vid-Access.exe";

/// Registry key of this app (settings).
pub const REG_SUBKEY: &str = r"Software\VidAccess\App";
/// Registry key of the v1.7.0 Python app (read-only source for migration).
pub const LEGACY_REG_SUBKEY: &str = r"Software\VidDownloader\App";
/// Registry key of the earlier Rust dev build ("Vid Rust (dev)"): migrated once.
pub const PREV_REG_SUBKEY: &str = r"Software\VidDownloaderRust\Dev";

/// Directory name under %APPDATA% for player state and playlists.
pub const APP_APPDATA_DIR: &str = "Vid-Access";
/// Directory name under %LOCALAPPDATA% for the extracted tools.
pub const APP_TOOLS_ROOT: &str = "Vid-Access";

/// Directory of the v1.7.0 Python app under %APPDATA% (playlist migration source).
pub const LEGACY_APPDATA_DIR: &str = "VidDownloader";
/// Directories of the earlier Rust dev build (migration sources).
pub const PREV_APPDATA_DIR: &str = "VidDownloaderRust";
pub const PREV_TOOLS_ROOT: &str = "VidDownloaderRust";

/// Old default download folder name under Downloads (v1.7.0).
pub const LEGACY_DEFAULT_DOWNLOAD_NAME: &str = "vid downloader";
/// Old default download folder of the earlier Rust dev build.
pub const PREV_DEFAULT_DOWNLOAD_NAME: &str = "Vid Rust";
/// Default download folder name under Downloads.
pub const DOWNLOAD_FOLDER_NAME: &str = "Vid-Access";
