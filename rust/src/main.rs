#![windows_subsystem = "windows"]

mod assets;
mod clipboard;
mod ytproc;
mod config;
mod download;
mod history;
mod i18n;
mod identity;
mod player;
mod playlist;
mod search;
mod speech;
mod tools;
mod updater;
mod ytmusic;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MenuLevel {
    Main,
    PlayOptions,
    SearchMode,
    Settings,
    Theme,
    Lang,
    AudioOut,
    Format,
    Quality,
    Pitch,
    Info,
    SortFilter,
}

#[derive(Clone, Debug)]
enum MenuAction {
    Open(MenuLevel),
    Back,
    PlayVideo,
    PlayAudioOnly,
    CopyLink,
    SetMode(&'static str),
    SetTheme(&'static str),
    SetLang(&'static str),
    SetAudio(String, String),
    BrowseFolder,
    SetFormat(&'static str),
    SetQuality(String),
    SetPitch(i32),
    UpdateCheck,
    Help,
    About,
    Donate,
    SetSort(SortMode),
    SetTimeFilter(TimeFilter),
    OpenHistory,
}

/// Order of the search result list (default: YouTube relevance).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SortMode {
    Relevance,
    Newest,
    Oldest,
    DurationShort,
    DurationLong,
}

impl SortMode {
    fn label_key(self) -> &'static str {
        match self {
            SortMode::Relevance => "sort_relevance",
            SortMode::Newest => "sort_newest",
            SortMode::Oldest => "sort_oldest",
            SortMode::DurationShort => "sort_dur_short",
            SortMode::DurationLong => "sort_dur_long",
        }
    }
}

/// Upload-age filter for the search result list (approximate; YouTube only
/// gives a rounded relative age like "2 minggu lalu").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TimeFilter {
    All,
    Week,
    Month,
    Year,
}

impl TimeFilter {
    fn label_key(self) -> &'static str {
        match self {
            TimeFilter::All => "time_all",
            TimeFilter::Week => "time_week",
            TimeFilter::Month => "time_month",
            TimeFilter::Year => "time_year",
        }
    }

    fn limit_secs(self) -> Option<u64> {
        match self {
            TimeFilter::All => None,
            TimeFilter::Week => Some(7 * 86_400),
            TimeFilter::Month => Some(30 * 86_400),
            TimeFilter::Year => Some(365 * 86_400),
        }
    }
}

#[derive(Clone)]
struct MenuItem {
    label: String,
    checked: bool,
    action: MenuAction,
}

#[derive(Clone, Copy, Debug)]
struct MenuState {
    level: MenuLevel,
    focus: usize,
}

#[derive(Clone)]
struct InfoDialog {
    title: String,
    body: String,
    ok_label: Option<String>,
}

/// First-run tool extraction progress (release builds only).
struct SetupState {
    rx: Receiver<assets::SetupEvent>,
    progress: f32,
    msg: String,
    err: Option<String>,
    focus_pending: bool,
    retry_id: Option<egui::Id>,
    quit_id: Option<egui::Id>,
}

fn quality_list(fmt: &str) -> &'static [&'static str] {
    match fmt {
        "Audio (MP3)" => &["320kbps", "128kbps"],
        "Audio (WAV)" => &["Lossless 16-bit (CD Quality)", "Studio 24-bit (Hi-Res)"],
        _ => &["1080p", "720p", "480p", "Terbaik"],
    }
}

fn quality_menu_label(lang: &str, fmt: &str) -> &'static str {
    match fmt {
        "Audio (MP3)" => i18n::t(lang, "audio_quality"),
        "Audio (WAV)" => i18n::t(lang, "wav_quality"),
        _ => i18n::t(lang, "menu_quality"),
    }
}

fn apply_theme(ctx: &egui::Context, theme: &str) {
    let mut v = match theme {
        "Terang" => egui::Visuals::light(),
        _ => egui::Visuals::dark(),
    };
    match theme {
        "Biru Malam" => {
            v.panel_fill = egui::Color32::from_rgb(14, 22, 40);
            v.window_fill = egui::Color32::from_rgb(18, 28, 48);
            v.selection.bg_fill = egui::Color32::from_rgb(40, 90, 180);
        }
        "Matrix" => {
            v.panel_fill = egui::Color32::from_rgb(4, 12, 6);
            v.window_fill = egui::Color32::from_rgb(6, 18, 9);
            v.override_text_color = Some(egui::Color32::from_rgb(120, 255, 160));
            v.selection.bg_fill = egui::Color32::from_rgb(20, 120, 50);
        }
        _ => {}
    }
    // Improve readability for sighted users: disabled buttons and secondary
    // text share the noninteractive style, so keep its text dark enough on the
    // light theme (default was too pale) and give buttons a visible outline.
    if theme == "Terang" {
        v.widgets.noninteractive.fg_stroke.color = egui::Color32::from_gray(72);
        v.widgets.noninteractive.bg_fill = egui::Color32::from_gray(238);
        v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_gray(205));
        // Disabled controls were faded to 50% (almost invisible on light bg).
        v.disabled_alpha = 0.8;
    }
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
    });
}

#[derive(Default)]
struct FocusIds {
    search: Option<egui::Id>,
    search_btn: Option<egui::Id>,
    play: Option<egui::Id>,
    download: Option<egui::Id>,
    add: Option<egui::Id>,
    playlists: Option<egui::Id>,
    items: Vec<egui::Id>,
    empty_list: Option<egui::Id>,
    popup_play: Option<egui::Id>,
    popup_download: Option<egui::Id>,
    popup_close: Option<egui::Id>,
}

#[derive(Clone, Copy)]
enum FocusTarget {
    Item(usize),
    SearchBtn,
    Search,
    EmptyList,
}

/// Result of a click or key press on the results list (handled after the UI
/// closure so the list can be mutated freely). Mirrors Qt ExtendedSelection:
/// plain = single, Ctrl = toggle, Shift = range from anchor, Ctrl+Arrow = move
/// the cursor without changing the selection.
#[derive(Clone, Copy)]
enum SelCmd {
    Only(usize),
    Toggle(usize),
    Extend(usize),
    MoveCursor(usize),
}

#[derive(Default)]
struct PlIds {
    picker_list: Vec<egui::Id>,
    picker_new: Option<egui::Id>,
    picker_add: Option<egui::Id>,
    picker_cancel: Option<egui::Id>,
    mgr_pl: Vec<egui::Id>,
    mgr_items: Vec<egui::Id>,
    mgr_single: Option<egui::Id>,
    mgr_all: Option<egui::Id>,
    mgr_new: Option<egui::Id>,
    mgr_close: Option<egui::Id>,
    mgr_up: Option<egui::Id>,
    mgr_down: Option<egui::Id>,
    mgr_remove: Option<egui::Id>,
    mgr_rename: Option<egui::Id>,
    mgr_delete: Option<egui::Id>,
    input: Option<egui::Id>,
    input_ok: Option<egui::Id>,
    input_cancel: Option<egui::Id>,
    confirm_yes: Option<egui::Id>,
    confirm_no: Option<egui::Id>,
}

struct PlPicker {
    sel: usize,
    focus_pending: bool,
    hint: String,
}

struct PlManager {
    sel_pl: usize,
    sel_item: usize,
    focus_pending: bool,
    status: String,
}

#[derive(Clone, Copy, PartialEq)]
enum PlInputKind {
    NewPicker,
    NewManager,
    Rename,
}

struct PlInput {
    kind: PlInputKind,
    text: String,
    err: String,
    focus_pending: bool,
}

struct PlConfirm {
    pid: String,
    name: String,
    count: usize,
    focus_pending: bool,
}

/// Play-history dialog state (“Riwayat”).
struct HistUi {
    sel: usize,
    focus_pending: bool,
    status: String,
    confirm: bool,
    confirm_focus_yes: bool,
}

#[derive(Default)]
struct HistIds {
    list: Vec<egui::Id>,
    play: Option<egui::Id>,
    remove: Option<egui::Id>,
    clear: Option<egui::Id>,
    close: Option<egui::Id>,
    confirm_yes: Option<egui::Id>,
    confirm_no: Option<egui::Id>,
}

#[derive(Clone)]
enum UpdateState {
    Available,
    Downloading(u32, u64),
    Installing,
    Failed(String),
}

struct UpdateDialog {
    info: updater::ReleaseInfo,
    state: UpdateState,
    focus_pending: bool,
}

#[derive(Default)]
struct UpdateIds {
    install: Option<egui::Id>,
    later: Option<egui::Id>,
    ok: Option<egui::Id>,
}

#[derive(Clone)]
struct PlayReq {
    urls: Vec<String>,
    video_mode: bool,
    label: Option<String>,
    attempt: u8,
    started: Instant,
}

struct App {
    settings: config::Settings,
    tools: tools::Tools,
    speech: speech::Speech,

    query: String,
    /// Set when the user has moved into the results after a search (scrolled,
    /// clicked or arrowed): the next typed character replaces the old query
    /// instead of being appended to it. Cleared by that first character (so a
    /// refined query keeps what was just typed), by a cursor key, by a click
    /// inside the box, or by starting a search.
    search_replace_armed: bool,
    /// Row to bring into view on the next frame (Home/End, arrow moves).
    scroll_to_row: Option<usize>,
    results: Vec<search::SearchItem>,
    /// Full list from the last search/album fetch; `results` is the visible
    /// (sorted and time-filtered) view of it.
    all_results: Vec<search::SearchItem>,
    sort_mode: SortMode,
    time_filter: TimeFilter,
    /// Cursor row (keyboard focus / anchor for Shift+Arrow).
    selected: Option<usize>,
    /// Multi-selection set shown as selected rows and used by Play/Download/
    /// Add to Playlist/Copy Link.
    checked: BTreeSet<usize>,
    anchor: Option<usize>,
    status: String,
    searching: bool,
    search_rx: Option<Receiver<search::SearchEvent>>,

    downloading: bool,
    dl_queue: Option<download::Queue>,
    progress: Option<(f32, String)>,
    setup: Option<SetupState>,

    clip_popup: Option<clipboard::LinkInfo>,
    clip_popup_focus_pending: bool,
    last_clipboard: String,
    last_prompted: String,
    last_clip_poll: Instant,

    mpv: Option<player::MpvPlayer>,
    audio_devices: Vec<(String, String)>,
    last_device_check: Instant,
    pitch: i32,

    menu: Option<MenuState>,
    menu_items: Vec<MenuItem>,
    menu_ids: Vec<egui::Id>,
    menu_focus_pending: bool,
    info_dialog: Option<InfoDialog>,
    info_focus_pending: bool,
    info_ok_id: Option<egui::Id>,

    album_rx: Option<Receiver<search::AlbumEvent>>,
    album_loading_title: Option<String>,
    album_loading_url: Option<String>,
    saved_album_results: Option<(Vec<search::SearchItem>, String)>,
    last_play: Option<PlayReq>,

    pl_store: playlist::Store,
    pl_picker: Option<PlPicker>,
    pl_manager: Option<PlManager>,
    pl_input: Option<PlInput>,
    pl_confirm: Option<PlConfirm>,
    pl_ids: PlIds,

    history: history::Store,
    hist_ui: Option<HistUi>,
    hist_ids: HistIds,

    startup: Instant,
    update_checked: bool,
    update_rx: Option<Receiver<updater::UpdateEvent>>,
    update_dialog: Option<UpdateDialog>,
    update_ids: UpdateIds,
    notice_shown: bool,

    initial_focus_done: bool,
    pending_focus: Option<FocusTarget>,
    ids: FocusIds,
}

fn read_clipboard() -> Option<String> {
    let mut cb = arboard::Clipboard::new().ok()?;
    cb.get_text().ok()
}

fn dur_key(it: &search::SearchItem) -> f64 {
    it.duration.unwrap_or(f64::INFINITY)
}

fn focus_widget(ctx: &egui::Context, id: egui::Id) {
    ctx.memory_mut(|m| {
        m.request_focus(id);
        // Cancel any queued Tab navigation, otherwise egui moves focus a second time.
        m.move_focus(egui::FocusDirection::None);
    });
}

fn consume_keys(i: &mut egui::InputState, keys: &[egui::Key]) {
    i.events.retain(|e| match e {
        egui::Event::Key { key, .. } => !keys.contains(key),
        _ => true,
    });
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = config::load();
        apply_theme(&cc.egui_ctx, &settings.theme);
        let setup = if assets::tools_ready() {
            None
        } else {
            let lang = settings.lang.clone();
            Some(SetupState {
                rx: assets::start_setup(cc.egui_ctx.clone(), lang.clone()),
                progress: 0.0,
                msg: i18n::setup_preparing(&lang).to_string(),
                err: None,
                focus_pending: false,
                retry_id: None,
                quit_id: None,
            })
        };
        let tools = tools::discover();
        // When tools still need extraction, do NOT load the old NVDA DLL yet:
        // Windows keeps a loaded DLL locked, which would make the setup step
        // fail with "could not move nvdaControllerClient64.dll: Access is denied"
        // on every retry. Speech is loaded again after setup succeeds.
        let speech = if setup.is_some() {
            speech::Speech::load(None)
        } else {
            speech::Speech::load(tools.nvda_dll.as_deref())
        };
        Self {
            settings,
            tools,
            speech,
            query: String::new(),
            search_replace_armed: false,
            scroll_to_row: None,
            results: Vec::new(),
            all_results: Vec::new(),
            sort_mode: SortMode::Relevance,
            time_filter: TimeFilter::All,
            selected: None,
            checked: BTreeSet::new(),
            anchor: None,
            status: String::new(),
            searching: false,
            search_rx: None,
            downloading: false,
            dl_queue: None,
            progress: None,
            setup,
            clip_popup: None,
            clip_popup_focus_pending: false,
            last_clipboard: String::new(),
            last_prompted: String::new(),
            last_clip_poll: Instant::now() - Duration::from_secs(5),
            mpv: None,
            audio_devices: Vec::new(),
            last_device_check: Instant::now(),
            pitch: 0,
            menu: None,
            menu_items: Vec::new(),
            menu_ids: Vec::new(),
            menu_focus_pending: false,
            info_dialog: None,
            info_focus_pending: false,
            info_ok_id: None,
            album_rx: None,
            album_loading_title: None,
            album_loading_url: None,
            saved_album_results: None,
            last_play: None,
            pl_store: playlist::Store::load(),
            pl_picker: None,
            pl_manager: None,
            pl_input: None,
            pl_confirm: None,
            pl_ids: PlIds::default(),
            history: history::Store::load(),
            hist_ui: None,
            hist_ids: HistIds::default(),
            startup: Instant::now(),
            update_checked: false,
            update_rx: None,
            update_dialog: None,
            update_ids: UpdateIds::default(),
            notice_shown: false,
            initial_focus_done: false,
            pending_focus: None,
            ids: FocusIds::default(),
        }
    }

    fn lang(&self) -> &str {
        self.settings.lang.as_str()
    }

    fn speak(&self, text: &str) {
        self.speech.speak(text);
    }

    fn say_status(&mut self, msg: String) {
        self.status = msg.clone();
        self.speak(&msg);
    }

    /// Selected rows in list order. Empty when nothing is selected.
    fn selection(&self) -> Vec<usize> {
        self.checked
            .iter()
            .copied()
            .filter(|i| *i < self.results.len())
            .collect()
    }

    /// Plain selection: only row i, cursor and anchor at i.
    fn select_only(&mut self, i: usize) {
        if i >= self.results.len() {
            return;
        }
        self.selected = Some(i);
        self.anchor = Some(i);
        self.checked.clear();
        self.checked.insert(i);
    }

    /// Ctrl+click / Ctrl+Space: toggle row i in the selection.
    fn toggle_checked(&mut self, i: usize) {
        if i >= self.results.len() {
            return;
        }
        self.selected = Some(i);
        self.anchor = Some(i);
        if !self.checked.remove(&i) {
            self.checked.insert(i);
        }
    }

    /// Shift+click / Shift+Arrow: select the inclusive range anchor..=i.
    fn extend_checked(&mut self, i: usize) {
        if i >= self.results.len() {
            return;
        }
        let a = self
            .anchor
            .unwrap_or_else(|| self.selected.unwrap_or(i))
            .min(self.results.len() - 1);
        let (lo, hi) = if a <= i { (a, i) } else { (i, a) };
        self.checked = (lo..=hi).collect();
        self.selected = Some(i);
    }

    fn select_all(&mut self) {
        if self.results.is_empty() {
            return;
        }
        self.checked = (0..self.results.len()).collect();
        if self.selected.is_none() {
            self.selected = Some(0);
        }
        self.anchor = Some(0);
    }

    fn clear_selection(&mut self) {
        self.selected = None;
        self.checked.clear();
        self.anchor = None;
    }

    fn play_enabled(&self) -> bool {
        !self.selection().is_empty() || !self.query.trim().is_empty()
    }

    fn start_search(&mut self, ctx: &egui::Context) {
        let q = self.query.trim().to_string();
        if q.is_empty() || self.searching {
            return;
        }
        self.status = i18n::t(self.lang(), "searching").to_string();
        // A search starts a new query: nothing to replace yet. Replacement is
        // only armed once the user moves into the results (scroll/click/arrow).
        self.search_replace_armed = false;
        self.results.clear();
        self.clear_selection();
        self.searching = true;
        self.search_rx = Some(search::spawn(
            ctx.clone(),
            self.tools.yt_dlp.clone(),
            q,
            self.settings.search_mode.clone(),
        ));
    }

    /// Queue one or more jobs as a single task (one Download click). If a task
    /// is already running, the new one waits and a status announces the queue
    /// size, like v1.7.0.
    fn enqueue_download(&mut self, ctx: &egui::Context, jobs: Vec<download::DownloadJob>) {
        if jobs.is_empty() {
            return;
        }
        let lang = self.lang().to_string();
        if self.dl_queue.is_none() {
            self.dl_queue = Some(download::Queue::start(ctx.clone(), self.tools.clone()));
        }
        let was_downloading = self.downloading;
        let task = download::DownloadTask {
            jobs,
            format: self.settings.format.clone(),
            quality: self.settings.quality.clone(),
            pitch: self.pitch,
            download_path: std::path::PathBuf::from(&self.settings.download_path),
            lang: lang.clone(),
        };
        if let Some(q) = &self.dl_queue {
            q.submit(task);
        }
        if was_downloading {
            let n = self.dl_queue.as_ref().map(|q| q.waiting()).unwrap_or(1);
            let msg = i18n::queued_msg(&lang, n);
            self.say_status(msg);
        } else {
            self.downloading = true;
            self.progress = Some((0.0, i18n::t(&lang, "searching").to_string()));
        }
    }

    fn start_download(
        &mut self,
        ctx: &egui::Context,
        url: String,
        title: String,
        is_album: bool,
        playlist_title: Option<String>,
        playlist_index: Option<u32>,
    ) {
        let album_key = if is_album { url.clone() } else { String::new() };
        let job = download::DownloadJob {
            url,
            playlist_title: if is_album {
                Some(title.clone())
            } else {
                playlist_title
            },
            title,
            playlist_index,
            is_album,
            album_key,
            album_artist: String::new(),
        };
        self.enqueue_download(ctx, vec![job]);
    }

    fn start_download_from_ui(&mut self, ctx: &egui::Context) {
        let idxs = self.selection();
        if !idxs.is_empty() {
            let jobs: Vec<download::DownloadJob> = idxs
                .iter()
                .filter_map(|i| self.results.get(*i))
                .map(|item| download::DownloadJob {
                    url: item.url.clone(),
                    title: item.title.clone(),
                    playlist_title: if item.is_album {
                        Some(item.title.clone())
                    } else {
                        item.playlist_title.clone()
                    },
                    playlist_index: item.playlist_index,
                    is_album: item.is_album,
                    album_key: if item.is_album {
                        item.url.clone()
                    } else {
                        item.album_key.clone()
                    },
                    album_artist: if item.is_album {
                        item.channel.clone()
                    } else {
                        String::new()
                    },
                })
                .collect();
            self.enqueue_download(ctx, jobs);
            return;
        }
        let q = self.query.trim().to_string();
        if q.is_empty() {
            return;
        }
        let title = q.clone();
        self.start_download(ctx, q, title, false, None, None);
    }

    fn poll_workers(&mut self) {
        // Watch the mpv child: surface a failure instead of leaving a stale
        // "Memutar Video..." status when mpv dies (e.g. yt-dlp extraction error).
        let exited = self.mpv.as_mut().and_then(|p| p.exited());
        if let Some(status) = exited {
            self.mpv = None;
            if !status.success() {
                let lang = self.lang().to_string();
                let retry = self.last_play.clone().filter(|r| {
                    r.attempt < 2
                        && (r.urls.len() == 1 || r.started.elapsed() < Duration::from_secs(15))
                });
                if let Some(req) = retry {
                    let msg = i18n::retry_playing(&lang).to_string();
                    self.status = msg.clone();
                    self.speak(&msg);
                    self.start_mpv(req.urls, req.video_mode, req.label, req.attempt + 1);
                } else {
                    let detail = player::MpvPlayer::last_error().unwrap_or_else(|| {
                        format!("mpv exited (code {:?})", status.code())
                    });
                    let msg = i18n::play_failed(&lang, &detail);
                    self.last_play = None;
                    self.say_status(msg);
                }
            } else {
                self.last_play = None;
            }
        }

        // Album fetch events (tracks list or playable URLs)
        if let Some(rx) = &self.album_rx {
            if let Ok(ev) = rx.try_recv() {
                self.album_rx = None;
                let lang = self.lang().to_string();
                match ev {
                    search::AlbumEvent::Tracks(Ok(items)) => {
                        let n = items.len();
                        self.all_results = items;
                        self.sort_mode = SortMode::Relevance;
                        self.time_filter = TimeFilter::All;
                        self.apply_results_view();
                        if n > 0 {
                            self.select_only(0);
                        } else {
                            self.clear_selection();
                        }
                        let msg = if n > 0 {
                            i18n::status_found(&lang, n)
                        } else {
                            i18n::t(&lang, "no_results").to_string()
                        };
                        self.status = msg.clone();
                        self.speak(&msg);
                        if n > 0 {
                            self.pending_focus = Some(FocusTarget::Item(0));
                        }
                    }
                    search::AlbumEvent::Tracks(Err(e)) => {
                        let msg = i18n::album_load_failed(&lang, &e);
                        self.say_status(msg);
                    }
                    search::AlbumEvent::Urls(Ok(urls)) => {
                        let title = self.album_loading_title.take().unwrap_or_default();
                        let album_url = self.album_loading_url.take().unwrap_or_default();
                        let msg = i18n::playing_album(&lang, &title);
                        self.status = msg.clone();
                        self.speak(&msg);
                        if !album_url.is_empty() {
                            self.history.add(history::Entry {
                                kind: "album".to_string(),
                                title: title.clone(),
                                url: album_url,
                                channel: String::new(),
                                duration: None,
                                played_at: history::now_unix(),
                            });
                        }
                        let label = format!("album:{title}");
                        self.play_urls(urls, true, Some(&label));
                    }
                    search::AlbumEvent::Urls(Err(e)) => {
                        self.album_loading_title = None;
                        let msg = i18n::play_album_failed(&lang, &e);
                        self.say_status(msg);
                    }
                }
            }
        }

        // Search events
        let ev = self.search_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(ev) = ev {
            self.search_rx = None;
            self.searching = false;
            match ev {
                search::SearchEvent::Found(items) => {
                    let n = items.len();
                    self.all_results = items;
                    self.sort_mode = SortMode::Relevance;
                    self.time_filter = TimeFilter::All;
                    self.apply_results_view();
                    if n > 0 {
                        self.select_only(0);
                    } else {
                        self.clear_selection();
                    }
                    let msg = if n > 0 {
                        i18n::status_found(self.lang(), n)
                    } else {
                        i18n::t(self.lang(), "no_results").to_string()
                    };
                    self.status = msg.clone();
                    self.speak(&msg);
                    if n > 0 {
                        self.pending_focus = Some(FocusTarget::Item(0));
                    }
                }
                search::SearchEvent::Error(e) => {
                    let msg = i18n::search_error(self.lang(), &e);
                    self.say_status(msg);
                }
            }
        }

        // Download events (persistent queue: Done fires when the queue drains)
        let evs: Vec<download::DownloadEvent> = self
            .dl_queue
            .as_ref()
            .map(|q| q.try_iter())
            .unwrap_or_default();
        for ev in evs {
            match ev {
                download::DownloadEvent::Progress(pct, msg) => {
                    self.progress = Some((pct, msg));
                }
                download::DownloadEvent::Done { ok, msg } => {
                    self.downloading = false;
                    self.progress = None;
                    self.status = msg.clone();
                    self.speak(&msg);
                    let lang = self.lang().to_string();
                    let title = i18n::t(
                        &lang,
                        if ok { "dl_done_title" } else { "dl_fail_title" },
                    )
                    .to_string();
                    self.open_info(&title, &msg);
                }
            }
        }
    }

    fn poll_setup(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        if let Some(st) = &self.setup {
            while let Ok(ev) = st.rx.try_recv() {
                events.push(ev);
            }
        }
        if events.is_empty() {
            return;
        }
        for ev in events {
            match ev {
                assets::SetupEvent::Progress(p, m) => {
                    if let Some(st) = &mut self.setup {
                        st.progress = p;
                        st.msg = m;
                    }
                    ctx.request_repaint();
                }
                assets::SetupEvent::Done(res) => match res {
                    Ok(()) => {
                        self.setup = None;
                        self.tools = tools::discover();
                        self.speech = speech::Speech::load(self.tools.nvda_dll.as_deref());
                        let lang = self.lang().to_string();
                        self.status = i18n::setup_ready(&lang).to_string();
                        self.refocus_list();
                    }
                    Err(e) => {
                        let lang = self.lang().to_string();
                        if let Some(st) = &mut self.setup {
                            st.msg = i18n::setup_failed(&lang, &e);
                            st.err = Some(e);
                            st.focus_pending = true;
                        }
                        ctx.request_repaint();
                    }
                },
            }
        }
    }

    fn retry_setup(&mut self, ctx: &egui::Context) {
        let lang = self.lang().to_string();
        self.setup = Some(SetupState {
            rx: assets::start_setup(ctx.clone(), lang.clone()),
            progress: 0.0,
            msg: i18n::setup_preparing(&lang).to_string(),
            err: None,
            focus_pending: false,
            retry_id: None,
            quit_id: None,
        });
    }

    fn draw_setup(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, lang: &str) {
        let mut do_retry = false;
        let mut do_quit = false;
        let mut focus_id: Option<egui::Id> = None;
        if let Some(st) = self.setup.as_mut() {
            ui.vertical_centered(|ui| {
                ui.add_space(110.0);
                ui.heading(i18n::setup_title(lang));
                ui.add_space(14.0);
                if st.err.is_some() {
                    ui.label(st.msg.clone());
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        let retry = ui.button(i18n::setup_retry(lang));
                        st.retry_id = Some(retry.id);
                        if retry.clicked() {
                            do_retry = true;
                        }
                        ui.add_space(8.0);
                        let quit = ui.button(i18n::setup_quit(lang));
                        st.quit_id = Some(quit.id);
                        if quit.clicked() {
                            do_quit = true;
                        }
                    });
                } else {
                    let pb = ui.add(
                        egui::ProgressBar::new(st.progress.clamp(0.0, 1.0))
                            .desired_width(360.0)
                            .show_percentage(),
                    );
                    ui.ctx().accesskit_node_builder(pb.id, |node| {
                        node.set_label(i18n::setup_title(lang).to_string());
                    });
                    ui.add_space(10.0);
                    ui.label(st.msg.clone());
                }
            });
            if st.focus_pending {
                if let Some(id) = st.retry_id {
                    focus_id = Some(id);
                }
                st.focus_pending = false;
            }
        }
        if let Some(id) = focus_id {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        if do_retry {
            self.retry_setup(ctx);
        }
        if do_quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn refresh_audio_devices(&mut self) {
        if let Some(exe) = self.tools.mpv_exe.clone() {
            self.audio_devices = player::list_audio_devices(&exe);
        }
    }

    fn play_urls(&mut self, urls: Vec<String>, video_mode: bool, label: Option<&str>) {
        if urls.is_empty() {
            return;
        }
        let Some(mpv_exe) = self.tools.mpv_exe.clone() else {
            let msg = i18n::mpv_missing(self.lang()).to_string();
            self.say_status(msg);
            return;
        };
        if !self.settings.audio_device_id.is_empty() {
            self.refresh_audio_devices();
        }
        if !self.settings.audio_device_id.is_empty()
            && !self
                .audio_devices
                .iter()
                .any(|(id, _)| *id == self.settings.audio_device_id)
        {
            let lost = if self.settings.audio_device_name.is_empty() {
                self.settings.audio_device_id.clone()
            } else {
                self.settings.audio_device_name.clone()
            };
            self.settings.audio_device_id.clear();
            self.settings.audio_device_name.clear();
            config::save(&self.settings);
            let fallback = i18n::t(self.lang(), "audio_output_default_short").to_string();
            let msg = i18n::audio_output_lost(self.lang(), &lost, &fallback);
            self.status = msg.clone();
            self.speak(&msg);
        }
        self.start_mpv(urls, video_mode, label.map(|s| s.to_string()), 0);
    }

    fn start_mpv(
        &mut self,
        urls: Vec<String>,
        video_mode: bool,
        label: Option<String>,
        attempt: u8,
    ) {
        let Some(mpv_exe) = self.tools.mpv_exe.clone() else {
            let msg = i18n::mpv_missing(self.lang()).to_string();
            self.say_status(msg);
            return;
        };
        self.mpv = None;
        let script = self.tools.script.clone();
        let yt_dlp = self.tools.yt_dlp.clone();
        let lang = self.lang().to_string();
        let dev = self.settings.audio_device_id.clone();
        match player::MpvPlayer::spawn(
            &mpv_exe,
            script.as_deref(),
            &yt_dlp,
            &urls,
            video_mode,
            &lang,
            &dev,
            label.as_deref(),
        ) {
            Ok(p) => {
                self.mpv = Some(p);
                self.status = player::playing_status(&lang, video_mode);
                self.last_play = Some(PlayReq {
                    urls,
                    video_mode,
                    label,
                    attempt,
                    started: Instant::now(),
                });
            }
            Err(e) => {
                let msg = i18n::mpv_start_failed(&lang, &e.to_string());
                self.say_status(msg);
            }
        }
    }

    fn start_album_play(&mut self, ctx: &egui::Context) {
        let sel = self.selection();
        let Some(item) = sel
            .first()
            .and_then(|i| self.results.get(*i))
            .filter(|it| it.is_album)
            .cloned()
        else {
            return;
        };
        if item.url.trim().is_empty() {
            let lang = self.lang().to_string();
            let msg = i18n::play_album_failed(&lang, i18n::album_no_id(&lang));
            self.say_status(msg);
            return;
        }
        let lang = self.lang().to_string();
        self.status = i18n::t(&lang, "loading_album_play").to_string();
        self.album_loading_title = Some(item.title.clone());
        self.album_loading_url = Some(item.url.clone());
        self.album_rx = Some(search::spawn_album_fetch(
            ctx.clone(),
            self.tools.yt_dlp.clone(),
            item.url.clone(),
            true,
            Some(item.title.clone()),
        ));
    }

    fn start_album_load(&mut self, ctx: &egui::Context, idx: usize) {
        let Some(item) = self.results.get(idx).filter(|it| it.is_album).cloned() else {
            return;
        };
        if self.saved_album_results.is_none() {
            self.saved_album_results = Some((self.all_results.clone(), item.browse_id.clone()));
        }
        let lang = self.lang().to_string();
        self.status = i18n::t(&lang, "searching").to_string();
        self.album_rx = Some(search::spawn_album_fetch(
            ctx.clone(),
            self.tools.yt_dlp.clone(),
            item.url.clone(),
            false,
            Some(item.title.clone()),
        ));
    }

    fn play_from_main(&mut self, ctx: &egui::Context) {
        let sel = self.selection();
        if sel.len() == 1 {
            if let Some(item) = self.results.get(sel[0]).cloned() {
                if item.is_album {
                    self.start_album_play(ctx);
                } else {
                    self.record_played(&[item.clone()]);
                    self.play_urls(vec![item.url], true, None);
                }
                return;
            }
        } else if sel.len() > 1 {
            let items: Vec<search::SearchItem> = sel
                .iter()
                .filter_map(|i| self.results.get(*i))
                .cloned()
                .collect();
            let urls: Vec<String> = items
                .iter()
                .map(|it| it.url.clone())
                .filter(|u| !u.trim().is_empty())
                .collect();
            if !urls.is_empty() {
                self.record_played(&items);
                self.play_urls(urls, true, None);
                return;
            }
        }
        let q = self.query.trim().to_string();
        if q.is_empty() {
            let msg = i18n::t(self.lang(), "play_select_hint").to_string();
            self.say_status(msg);
            return;
        }
        self.play_urls(vec![q], true, None);
    }

    fn check_audio_device(&mut self) {
        if self.mpv.is_none() || self.settings.audio_device_id.is_empty() {
            return;
        }
        if self.last_device_check.elapsed() < Duration::from_millis(1500) {
            return;
        }
        self.last_device_check = Instant::now();
        self.refresh_audio_devices();
        if self.settings.audio_device_id.is_empty() {
            return;
        }
        if !self
            .audio_devices
            .iter()
            .any(|(id, _)| *id == self.settings.audio_device_id)
        {
            let lost = if self.settings.audio_device_name.is_empty() {
                self.settings.audio_device_id.clone()
            } else {
                self.settings.audio_device_name.clone()
            };
            self.settings.audio_device_id.clear();
            self.settings.audio_device_name.clear();
            config::save(&self.settings);
            if let Some(p) = &self.mpv {
                p.set_audio_device("");
            }
            let fallback = i18n::t(self.lang(), "audio_output_default_short").to_string();
            let msg = i18n::audio_output_lost(self.lang(), &lost, &fallback);
            self.status = msg.clone();
            self.speak(&msg);
        }
    }

    // ===================== SORT / FILTER (revisi 16) =====================

    /// Recompute `results` (visible list) from `all_results` using the current
    /// sort and upload-time filter. Resets cursor to the first row and returns
    /// the number of visible rows.
    fn apply_results_view(&mut self) -> usize {
        let limit = self.time_filter.limit_secs();
        let mut v: Vec<search::SearchItem> = self
            .all_results
            .iter()
            .filter(|it| match limit {
                None => true,
                Some(max) => it.age_secs.map(|a| a <= max).unwrap_or(false),
            })
            .cloned()
            .collect();
        match self.sort_mode {
            SortMode::Relevance => {}
            SortMode::Newest => v.sort_by_key(|it| it.age_secs.unwrap_or(u64::MAX)),
            SortMode::Oldest => v.sort_by_key(|it| match it.age_secs {
                Some(a) => (0u8, std::cmp::Reverse(a)),
                None => (1u8, std::cmp::Reverse(0)),
            }),
            SortMode::DurationShort => {
                v.sort_by(|a, b| dur_key(a).total_cmp(&dur_key(b)))
            }
            SortMode::DurationLong => v.sort_by(|a, b| match (a.duration, b.duration) {
                (Some(x), Some(y)) => y.total_cmp(&x),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }),
        }
        let n = v.len();
        self.results = v;
        self.checked.clear();
        self.anchor = None;
        if n > 0 {
            self.select_only(0);
            self.scroll_to_row = Some(0);
            self.pending_focus = Some(FocusTarget::Item(0));
        } else {
            self.clear_selection();
            self.pending_focus = Some(FocusTarget::EmptyList);
        }
        n
    }

    /// Remember played rows in the history (song rows and album rows; albums
    /// loaded via the album flow are recorded when their URLs arrive).
    fn record_played(&mut self, items: &[search::SearchItem]) {
        let played_at = history::now_unix();
        let entries: Vec<history::Entry> = items
            .iter()
            .map(|it| history::Entry {
                kind: if it.is_album { "album".to_string() } else { "song".to_string() },
                title: it.title.clone(),
                url: it.url.clone(),
                channel: it.channel.clone(),
                duration: it.duration,
                played_at,
            })
            .collect();
        self.history.add_many(entries);
    }

    // ===================== PLAY HISTORY (revisi 16) =====================

    fn open_history(&mut self) {
        self.hist_ui = Some(HistUi {
            sel: 0,
            focus_pending: true,
            status: String::new(),
            confirm: false,
            confirm_focus_yes: true,
        });
        self.hist_ids = HistIds::default();
    }

    fn history_close(&mut self) {
        self.hist_ui = None;
        self.refocus_list();
    }

    fn history_play(&mut self, ctx: &egui::Context) {
        let lang = self.lang().to_string();
        let Some(sel) = self.hist_ui.as_ref().map(|u| u.sel) else {
            return;
        };
        let Some(entry) = self.history.entries.get(sel).cloned() else {
            return;
        };
        if entry.kind == "album" {
            self.album_loading_title = Some(entry.title.clone());
            self.album_loading_url = Some(entry.url.clone());
            let msg = i18n::t(&lang, "loading_album_play").to_string();
            if let Some(u) = self.hist_ui.as_mut() {
                u.status = msg.clone();
            }
            self.status = msg.clone();
            self.speak(&msg);
            self.album_rx = Some(search::spawn_album_fetch(
                ctx.clone(),
                self.tools.yt_dlp.clone(),
                entry.url.clone(),
                true,
                Some(entry.title.clone()),
            ));
        } else {
            let mut e = entry.clone();
            e.played_at = history::now_unix();
            self.history.add(e);
            let msg = player::playing_status(&lang, true);
            if let Some(u) = self.hist_ui.as_mut() {
                u.status = msg.clone();
            }
            self.play_urls(vec![entry.url.clone()], true, None);
        }
    }

    fn history_remove_selected(&mut self) {
        let lang = self.lang().to_string();
        let Some(u) = self.hist_ui.as_mut() else {
            return;
        };
        let idx = u.sel;
        if idx >= self.history.entries.len() {
            return;
        }
        self.history.remove(idx);
        let count = self.history.entries.len();
        u.sel = idx.min(count.saturating_sub(1));
        let msg = i18n::history_removed(&lang).to_string();
        u.status = msg.clone();
        self.speak(&msg);
        self.hist_ids.list.clear();
    }

    fn history_clear_now(&mut self) {
        let lang = self.lang().to_string();
        self.history.clear();
        let msg = i18n::history_cleared(&lang).to_string();
        if let Some(u) = self.hist_ui.as_mut() {
            u.sel = 0;
            u.confirm = false;
            u.status = msg.clone();
        }
        self.speak(&msg);
        self.hist_ids.list.clear();
    }

    fn handle_history_keys(&mut self, ctx: &egui::Context) -> bool {
        if self.hist_ui.is_none() {
            return false;
        }
        let (esc, enter, space, up, down, tab, delete, left, right) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::Tab),
                i.key_pressed(egui::Key::Delete),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        if esc || enter || space || up || down || tab || delete || left || right {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        let focused = ctx.memory(|m| m.focused());
        let confirm = self.hist_ui.as_ref().map(|u| u.confirm).unwrap_or(false);

        if confirm {
            if esc {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Escape]));
                if let Some(u) = self.hist_ui.as_mut() {
                    u.confirm = false;
                    u.focus_pending = true;
                }
                return true;
            }
            if tab || left || right {
                ctx.input_mut(|i| {
                    consume_keys(
                        i,
                        &[
                            egui::Key::Tab,
                            egui::Key::ArrowLeft,
                            egui::Key::ArrowRight,
                        ],
                    )
                });
                let target = if focused == self.hist_ids.confirm_yes {
                    self.hist_ids.confirm_no
                } else {
                    self.hist_ids.confirm_yes
                };
                if let Some(id) = target {
                    focus_widget(ctx, id);
                }
                return true;
            }
            if enter || space {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Enter, egui::Key::Space]));
                let no_selected = self.hist_ids.confirm_no == focused;
                if no_selected {
                    if let Some(u) = self.hist_ui.as_mut() {
                        u.confirm = false;
                        u.focus_pending = true;
                    }
                } else {
                    self.history_clear_now();
                }
                return true;
            }
            return true;
        }

        let count = self.history.entries.len();
        let sel = self
            .hist_ui
            .as_ref()
            .map(|u| u.sel)
            .unwrap_or(0)
            .min(count.saturating_sub(1));
        if esc {
            ctx.input_mut(|i| consume_keys(i, &[egui::Key::Escape]));
            self.history_close();
            return true;
        }
        let in_list = focused
            .map(|f| self.hist_ids.list.contains(&f))
            .unwrap_or(false);
        if tab {
            ctx.input_mut(|i| consume_keys(i, &[egui::Key::Tab]));
            let shift = ctx.input(|i| i.modifiers.shift);
            let mut order: Vec<egui::Id> = Vec::new();
            if count > 0 {
                if let Some(id) = self.hist_ids.list.get(sel) {
                    order.push(*id);
                }
            }
            for id in [
                self.hist_ids.play,
                self.hist_ids.remove,
                self.hist_ids.clear,
                self.hist_ids.close,
            ] {
                if let Some(id) = id {
                    order.push(id);
                }
            }
            if !order.is_empty() {
                let cur = order
                    .iter()
                    .position(|x| Some(*x) == focused)
                    .unwrap_or(0);
                let n = order.len();
                let next = if shift { (cur + n - 1) % n } else { (cur + 1) % n };
                focus_widget(ctx, order[next]);
            }
            return true;
        }
        if in_list && count > 0 && (up || down) {
            ctx.input_mut(|i| {
                consume_keys(i, &[egui::Key::ArrowUp, egui::Key::ArrowDown])
            });
            let new_sel = if down {
                (sel + 1).min(count - 1)
            } else {
                sel.saturating_sub(1)
            };
            if let Some(u) = self.hist_ui.as_mut() {
                u.sel = new_sel;
            }
            if let Some(id) = self.hist_ids.list.get(new_sel) {
                focus_widget(ctx, *id);
            }
            return true;
        }
        if enter || space {
            ctx.input_mut(|i| consume_keys(i, &[egui::Key::Enter, egui::Key::Space]));
            if (in_list && count > 0) || focused == self.hist_ids.play {
                if count > 0 {
                    self.history_play(ctx);
                }
            } else if focused == self.hist_ids.remove {
                self.history_remove_selected();
            } else if focused == self.hist_ids.clear {
                if let Some(u) = self.hist_ui.as_mut() {
                    u.confirm = true;
                    u.focus_pending = true;
                }
            } else if focused == self.hist_ids.close {
                self.history_close();
            }
            return true;
        }
        if delete && count > 0 {
            ctx.input_mut(|i| consume_keys(i, &[egui::Key::Delete]));
            self.history_remove_selected();
            return true;
        }
        true
    }

    fn draw_history_dialog(&mut self, ctx: &egui::Context, lang: &str) {
        let Some(ui_state) = self.hist_ui.as_ref() else {
            return;
        };
        let entries = self.history.entries.clone();
        let sel = ui_state.sel.min(entries.len().saturating_sub(1));
        let status = ui_state.status.clone();
        let confirm = ui_state.confirm;
        let now = history::now_unix();
        let mut list_ids: Vec<egui::Id> = Vec::new();
        let mut play_id = None;
        let mut remove_id = None;
        let mut clear_id = None;
        let mut close_id = None;
        let mut click_row: Option<usize> = None;
        let mut dbl_row = false;
        let mut act_play = false;
        let mut act_remove = false;
        let mut act_clear = false;
        let mut act_close = false;
        let has_entries = !entries.is_empty();
        let list_label = i18n::t(lang, "history_list_label").to_string();
        let _ = egui::Modal::new(egui::Id::new("history_dialog")).show(ctx, |ui| {
            ui.set_min_width(720.0);
            ui.heading(i18n::t(lang, "history_title"));
            ui.add_space(4.0);
            ui.label(&list_label);
            ui.scope_builder(
                egui::UiBuilder::new()
                    .accessibility_role(egui::Role::List)
                    .accessibility_label(list_label.clone()),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("hist_list")
                        .max_height(320.0)
                        .min_scrolled_height(200.0)
                        .show(ui, |ui| {
                            ui.set_min_width(660.0);
                            if entries.is_empty() {
                                ui.label(i18n::t(lang, "history_empty"));
                            }
                            for (i, e) in entries.iter().enumerate() {
                                let ago = i18n::history_ago(lang, now - e.played_at);
                                let base = search::display_title(&e.title, e.duration);
                                let label = format!("{}. {} • {}", i + 1, base, ago);
                                let is_sel = i == sel && has_entries;
                                let resp = ui.selectable_label(is_sel, &label);
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::ListItem,
                                        true,
                                        label.clone(),
                                    )
                                });
                                ui.ctx().accesskit_node_builder(resp.id, |node| {
                                    node.set_selected(is_sel);
                                });
                                list_ids.push(resp.id);
                                if resp.clicked() {
                                    click_row = Some(i);
                                }
                                if resp.double_clicked() {
                                    click_row = Some(i);
                                    dbl_row = true;
                                }
                            }
                        });
                },
            );
            if !status.is_empty() {
                ui.add_space(2.0);
                ui.label(&status);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let b = ui
                    .push_id("hist_play", |ui| {
                        ui.add_enabled(
                            has_entries,
                            egui::Button::new(i18n::t(lang, "history_play")),
                        )
                    })
                    .inner;
                play_id = Some(b.id);
                if b.clicked() {
                    act_play = true;
                }
                let b = ui
                    .push_id("hist_remove", |ui| {
                        ui.add_enabled(
                            has_entries,
                            egui::Button::new(i18n::t(lang, "history_remove")),
                        )
                    })
                    .inner;
                remove_id = Some(b.id);
                if b.clicked() {
                    act_remove = true;
                }
                let b = ui
                    .push_id("hist_clear", |ui| {
                        ui.add_enabled(
                            has_entries,
                            egui::Button::new(i18n::t(lang, "history_clear")),
                        )
                    })
                    .inner;
                clear_id = Some(b.id);
                if b.clicked() {
                    act_clear = true;
                }
                let b = ui
                    .push_id("hist_close", |ui| {
                        ui.add(egui::Button::new(i18n::t(lang, "history_close")))
                    })
                    .inner;
                close_id = Some(b.id);
                if b.clicked() {
                    act_close = true;
                }
            });
        });
        self.hist_ids.list = list_ids;
        self.hist_ids.play = play_id;
        self.hist_ids.remove = remove_id;
        self.hist_ids.clear = clear_id;
        self.hist_ids.close = close_id;
        let pending = self
            .hist_ui
            .as_ref()
            .map(|u| u.focus_pending)
            .unwrap_or(false);
        if pending {
            let target = self
                .hist_ids
                .list
                .get(sel)
                .copied()
                .or(self.hist_ids.close);
            if let Some(id) = target {
                focus_widget(ctx, id);
            }
            if let Some(u) = self.hist_ui.as_mut() {
                u.focus_pending = false;
            }
        }
        if let Some(i) = click_row {
            if let Some(u) = self.hist_ui.as_mut() {
                u.sel = i;
                u.focus_pending = true;
            }
            if dbl_row {
                self.history_play(ctx);
            }
        }
        if act_play {
            self.history_play(ctx);
        }
        if act_remove {
            self.history_remove_selected();
        }
        if act_clear {
            if let Some(u) = self.hist_ui.as_mut() {
                u.confirm = true;
                u.confirm_focus_yes = true;
                u.focus_pending = true;
            }
        }
        if act_close {
            self.history_close();
        }

        if confirm {
            let mut yes = false;
            let mut no = false;
            let mut yes_id = None;
            let mut no_id = None;
            let _ = egui::Modal::new(egui::Id::new("history_clear_confirm")).show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.heading(i18n::t(lang, "history_clear"));
                ui.label(i18n::t(lang, "history_clear_confirm"));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let b = ui
                        .push_id("hist_yes", |ui| {
                            ui.add(egui::Button::new(i18n::t(lang, "playlist_ok")))
                        })
                        .inner;
                    yes_id = Some(b.id);
                    if b.clicked() {
                        yes = true;
                    }
                    let b = ui
                        .push_id("hist_no", |ui| {
                            ui.add(egui::Button::new(i18n::t(lang, "playlist_no")))
                        })
                        .inner;
                    no_id = Some(b.id);
                    if b.clicked() {
                        no = true;
                    }
                });
            });
            self.hist_ids.confirm_yes = yes_id;
            self.hist_ids.confirm_no = no_id;
            if pending {
                let yes_focus = self
                    .hist_ui
                    .as_ref()
                    .map(|u| u.confirm_focus_yes)
                    .unwrap_or(true);
                if let Some(id) = if yes_focus { yes_id } else { no_id } {
                    focus_widget(ctx, id);
                }
                if let Some(u) = self.hist_ui.as_mut() {
                    u.focus_pending = false;
                }
            }
            if yes {
                self.history_clear_now();
            }
            if no {
                if let Some(u) = self.hist_ui.as_mut() {
                    u.confirm = false;
                    u.focus_pending = true;
                }
            }
        }
    }

    // ===================== UPDATER =====================

    fn start_update_check(&mut self, ctx: &egui::Context, manual: bool) {
        if manual {
            let lang = self.lang().to_string();
            let msg = i18n::t(&lang, "update_checking").to_string();
            self.say_status(msg);
        }
        if self.update_rx.is_some() {
            return;
        }
        if self.update_dialog.is_some() {
            return;
        }
        self.update_rx = Some(updater::spawn_check(ctx.clone(), manual));
    }

    fn tick_updater(&mut self, ctx: &egui::Context) {
        if !cfg!(debug_assertions)
            && !self.update_checked
            && self.startup.elapsed() >= Duration::from_millis(2500)
            && self.setup.is_none()
            && self.update_dialog.is_none()
            && self.update_rx.is_none()
            && self.info_dialog.is_none()
            && self.hist_ui.is_none()
            && !self.playlist_modal_open()
        {
            self.update_checked = true;
            self.update_rx = Some(updater::spawn_check(ctx.clone(), false));
        }
        if !cfg!(debug_assertions)
            && !self.notice_shown
            && self.startup.elapsed() >= Duration::from_millis(700)
            && self.setup.is_none()
            && self.info_dialog.is_none()
            && self.update_dialog.is_none()
        {
            self.notice_shown = true;
            if !self.settings.v2_notice_shown {
                self.settings.v2_notice_shown = true;
                config::save(&self.settings);
                let lang = self.lang().to_string();
                let title = i18n::t(&lang, "v2_notice_title").to_string();
                let body = i18n::v2_notice_text(&lang);
                let ok = i18n::t(&lang, "ok_btn").to_string();
                self.open_info_ok(&title, &body, &ok);
                self.speak(i18n::v2_notice_speak(&lang));
            }
        }
        let events: Vec<updater::UpdateEvent> = self
            .update_rx
            .as_ref()
            .map(|rx| {
                let mut v = Vec::new();
                while let Ok(ev) = rx.try_recv() {
                    v.push(ev);
                }
                v
            })
            .unwrap_or_default();
        let mut clear_rx = false;
        for ev in events {
            let lang = self.lang().to_string();
            match ev {
                updater::UpdateEvent::Checked(res, manual) => {
                    clear_rx = true;
                    match res {
                        Ok(Some(info)) => {
                            let msg = i18n::update_available_msg(
                                &lang,
                                &info.tag,
                                identity::APP_VERSION,
                            );
                            self.status = msg.clone();
                            self.speak(&msg);
                            self.update_dialog = Some(UpdateDialog {
                                info,
                                state: UpdateState::Available,
                                focus_pending: true,
                            });
                            self.update_ids = UpdateIds::default();
                        }
                        Ok(None) => {
                            if manual {
                                let msg = i18n::update_uptodate(&lang, identity::APP_VERSION);
                                self.say_status(msg);
                            }
                        }
                        Err(e) => {
                            if manual {
                                let msg = i18n::update_check_failed(&lang, &e);
                                self.say_status(msg);
                            }
                        }
                    }
                }
                updater::UpdateEvent::DownloadProgress(pct, bytes) => {
                    if let Some(d) = self.update_dialog.as_mut() {
                        d.state = UpdateState::Downloading(pct, bytes);
                    }
                }
                updater::UpdateEvent::Downloaded(res) => {
                    clear_rx = true;
                    match res {
                        Ok(path) => {
                            if let Some(d) = self.update_dialog.as_mut() {
                                d.state = UpdateState::Installing;
                            }
                            let msg = i18n::t(&lang, "update_installing").to_string();
                            self.status = msg.clone();
                            self.speak(&msg);
                            match updater::apply_update(&path) {
                                Ok(()) => {
                                    // Exit at once: the batch file retries the copy
                                    // until this process has released the exe.
                                    std::process::exit(0);
                                }
                                Err(e) => {
                                    let msg = i18n::update_install_failed(&lang, &e);
                                    if let Some(d) = self.update_dialog.as_mut() {
                                        d.state = UpdateState::Failed(msg.clone());
                                        d.focus_pending = true;
                                    }
                                    self.status = msg.clone();
                                    self.speak(&msg);
                                }
                            }
                        }
                        Err(e) => {
                            let msg = i18n::update_download_failed(&lang, &e);
                            if let Some(d) = self.update_dialog.as_mut() {
                                d.state = UpdateState::Failed(msg.clone());
                                d.focus_pending = true;
                            }
                            self.status = msg.clone();
                            self.speak(&msg);
                        }
                    }
                }
            }
        }
        if clear_rx {
            self.update_rx = None;
        }
    }

    fn start_update_download(&mut self, ctx: &egui::Context) {
        let Some(d) = self.update_dialog.as_mut() else {
            return;
        };
        if !matches!(d.state, UpdateState::Available | UpdateState::Failed(_)) {
            return;
        }
        let info = d.info.clone();
        d.state = UpdateState::Downloading(0, 0);
        self.update_rx = Some(updater::spawn_download(ctx.clone(), info));
    }

    fn close_update_dialog(&mut self) {
        self.update_dialog = None;
        self.refocus_list();
    }

    fn handle_update_keys(&mut self, ctx: &egui::Context) -> bool {
        let Some(d) = self.update_dialog.as_ref() else {
            return false;
        };
        let state = d.state.clone();
        let (esc, enter, space, tab) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::Tab),
            )
        });
        if esc || enter || space || tab {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        let focused = ctx.memory(|m| m.focused());
        let can_close = matches!(state, UpdateState::Available | UpdateState::Failed(_));
        if esc {
            ctx.input_mut(|i| consume_keys(i, &[egui::Key::Escape]));
            if can_close {
                self.close_update_dialog();
            }
            return true;
        }
        if tab {
            ctx.input_mut(|i| consume_keys(i, &[egui::Key::Tab]));
            let order: Vec<egui::Id> = [
                self.update_ids.install,
                self.update_ids.later,
                self.update_ids.ok,
            ]
            .into_iter()
            .flatten()
            .collect();
            if !order.is_empty() {
                let cur = order
                    .iter()
                    .position(|x| Some(*x) == focused)
                    .unwrap_or(0);
                let shift = ctx.input(|i| i.modifiers.shift);
                let n = order.len();
                let next = if shift {
                    (cur + n - 1) % n
                } else {
                    (cur + 1) % n
                };
                focus_widget(ctx, order[next]);
            }
            return true;
        }
        if enter || space {
            ctx.input_mut(|i| consume_keys(i, &[egui::Key::Enter, egui::Key::Space]));
            let on_install = focused.is_some() && focused == self.update_ids.install;
            let on_later = focused.is_some() && focused == self.update_ids.later;
            let on_ok = focused.is_some() && focused == self.update_ids.ok;
            match state {
                UpdateState::Available => {
                    if on_later {
                        self.close_update_dialog();
                    } else if on_install || focused.is_none() {
                        self.start_update_download(ctx);
                    }
                }
                UpdateState::Failed(_) => {
                    if on_ok || focused.is_none() {
                        self.close_update_dialog();
                    }
                }
                _ => {}
            }
            return true;
        }
        true
    }

    fn draw_update_dialog(&mut self, ctx: &egui::Context, lang: &str) {
        let Some(d) = self.update_dialog.as_ref() else {
            return;
        };
        let info = d.info.clone();
        let state = d.state.clone();
        let focus_pending = d.focus_pending;
        let mut install_click = false;
        let mut later_click = false;
        let mut ok_click = false;
        let mut install_id = None;
        let mut later_id = None;
        let mut ok_id = None;
        let _ = egui::Modal::new(egui::Id::new("update_dialog")).show(ctx, |ui| {
            ui.set_min_width(620.0);
            ui.heading(i18n::t(lang, "update_available_title"));
            ui.add_space(4.0);
            ui.label(i18n::update_available_body(
                lang,
                &info.tag,
                identity::APP_VERSION,
            ));
            ui.add_space(4.0);
            ui.label(i18n::t(lang, "update_notes_label"));
            egui::ScrollArea::vertical()
                .id_salt("upd_notes")
                .max_height(300.0)
                .show(ui, |ui| {
                    ui.set_min_width(580.0);
                    let notes = if info.body.trim().is_empty() {
                        i18n::update_default_notes(lang).to_string()
                    } else {
                        info.body.clone()
                    };
                    ui.label(notes);
                });
            ui.add_space(8.0);
            match &state {
                UpdateState::Available => {}
                UpdateState::Downloading(pct, bytes) => {
                    ui.label(i18n::download_status(lang, *pct, *bytes));
                    ui.add(
                        egui::ProgressBar::new(*pct as f32 / 100.0).show_percentage(),
                    );
                }
                UpdateState::Installing => {
                    ui.label(i18n::t(lang, "update_installing"));
                }
                UpdateState::Failed(msg) => {
                    ui.label(msg);
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                match state {
                    UpdateState::Available => {
                        let b = ui
                            .push_id("upd_install", |ui| {
                                ui.button(i18n::t(lang, "update_install_btn"))
                            })
                            .inner;
                        install_id = Some(b.id);
                        if b.clicked() {
                            install_click = true;
                        }
                        let b = ui
                            .push_id("upd_later", |ui| {
                                ui.button(i18n::t(lang, "update_later_btn"))
                            })
                            .inner;
                        later_id = Some(b.id);
                        if b.clicked() {
                            later_click = true;
                        }
                    }
                    UpdateState::Failed(_) => {
                        let b = ui
                            .push_id("upd_ok", |ui| {
                                ui.button(i18n::t(lang, "link_close"))
                            })
                            .inner;
                        ok_id = Some(b.id);
                        if b.clicked() {
                            ok_click = true;
                        }
                    }
                    _ => {}
                }
            });
        });
        self.update_ids.install = install_id;
        self.update_ids.later = later_id;
        self.update_ids.ok = ok_id;
        if focus_pending {
            let target = match state {
                UpdateState::Available => install_id,
                UpdateState::Failed(_) => ok_id,
                _ => None,
            };
            if let Some(id) = target {
                focus_widget(ctx, id);
            }
            if let Some(d) = self.update_dialog.as_mut() {
                d.focus_pending = false;
            }
        }
        if install_click {
            self.start_update_download(ctx);
        }
        if later_click || ok_click {
            self.close_update_dialog();
        }
    }

    fn open_menu(&mut self) {
        self.menu = Some(MenuState {
            level: MenuLevel::Main,
            focus: 0,
        });
        self.menu_items.clear();
        self.menu_ids.clear();
        self.menu_focus_pending = true;
    }

    fn close_info(&mut self) {
        self.info_dialog = None;
        self.refocus_list();
    }

    fn open_info(&mut self, title: &str, body: &str) {
        self.info_dialog = Some(InfoDialog {
            title: title.to_string(),
            body: body.to_string(),
            ok_label: None,
        });
        self.info_focus_pending = true;
    }

    fn open_info_ok(&mut self, title: &str, body: &str, ok_label: &str) {
        self.open_info(title, body);
        if let Some(d) = self.info_dialog.as_mut() {
            d.ok_label = Some(ok_label.to_string());
        }
    }

    /// After a menu/dialog closes, put keyboard focus back on the results list
    /// (Qt returns focus to the list when the context menu closes).
    fn refocus_list(&mut self) {
        if self.results.is_empty() {
            self.pending_focus = Some(FocusTarget::EmptyList);
        } else {
            self.pending_focus = Some(FocusTarget::Item(self.selected.unwrap_or(0)));
        }
    }

    fn build_menu(&self, lang: &str) -> (String, Vec<MenuItem>) {
        let level = self
            .menu
            .map(|m| m.level)
            .unwrap_or(MenuLevel::Main);
        let mut items: Vec<MenuItem> = Vec::new();
        if level != MenuLevel::Main {
            items.push(MenuItem {
                label: i18n::t(lang, "back").to_string(),
                checked: false,
                action: MenuAction::Back,
            });
        }
        let title = match level {
            MenuLevel::Main => "Menu".to_string(),
            MenuLevel::PlayOptions => i18n::t(lang, "menu_play_options").to_string(),
            MenuLevel::SearchMode => i18n::t(lang, "menu_search_mode").to_string(),
            MenuLevel::Settings => i18n::t(lang, "menu_settings").to_string(),
            MenuLevel::Theme => i18n::t(lang, "menu_theme").to_string(),
            MenuLevel::Lang => i18n::t(lang, "menu_lang").to_string(),
            MenuLevel::AudioOut => i18n::t(lang, "menu_audio_output").to_string(),
            MenuLevel::Format => i18n::t(lang, "menu_format").to_string(),
            MenuLevel::Quality => quality_menu_label(lang, &self.settings.format).to_string(),
            MenuLevel::Pitch => i18n::t(lang, "menu_pitch").to_string(),
            MenuLevel::Info => i18n::t(lang, "info_menu").to_string(),
            MenuLevel::SortFilter => i18n::t(lang, "menu_sort_filter").to_string(),
        };
        let mk = |label: String, checked: bool, action: MenuAction| MenuItem {
            label,
            checked,
            action,
        };
        match level {
            MenuLevel::Main => {
                if !self.selection().is_empty() {
                    items.push(mk(
                        i18n::t(lang, "menu_play_options").to_string(),
                        false,
                        MenuAction::Open(MenuLevel::PlayOptions),
                    ));
                    items.push(mk(
                        i18n::t(lang, "menu_copy_link").to_string(),
                        false,
                        MenuAction::CopyLink,
                    ));
                }
                items.push(mk(
                    i18n::t(lang, "menu_search_mode").to_string(),
                    false,
                    MenuAction::Open(MenuLevel::SearchMode),
                ));
                if !self.results.is_empty() {
                    items.push(mk(
                        i18n::t(lang, "menu_sort_filter").to_string(),
                        false,
                        MenuAction::Open(MenuLevel::SortFilter),
                    ));
                }
                items.push(mk(
                    i18n::t(lang, "menu_history").to_string(),
                    false,
                    MenuAction::OpenHistory,
                ));
                items.push(mk(
                    i18n::t(lang, "menu_settings").to_string(),
                    false,
                    MenuAction::Open(MenuLevel::Settings),
                ));
                items.push(mk(
                    i18n::t(lang, "menu_format").to_string(),
                    false,
                    MenuAction::Open(MenuLevel::Format),
                ));
                items.push(mk(
                    quality_menu_label(lang, &self.settings.format).to_string(),
                    false,
                    MenuAction::Open(MenuLevel::Quality),
                ));
                items.push(mk(
                    i18n::t(lang, "menu_pitch").to_string(),
                    false,
                    MenuAction::Open(MenuLevel::Pitch),
                ));
                items.push(mk(
                    i18n::t(lang, "info_menu").to_string(),
                    false,
                    MenuAction::Open(MenuLevel::Info),
                ));
            }
            MenuLevel::SortFilter => {
                for mode in [
                    SortMode::Relevance,
                    SortMode::Newest,
                    SortMode::Oldest,
                    SortMode::DurationShort,
                    SortMode::DurationLong,
                ] {
                    items.push(mk(
                        i18n::t(lang, mode.label_key()).to_string(),
                        self.sort_mode == mode,
                        MenuAction::SetSort(mode),
                    ));
                }
                for tf in [TimeFilter::All, TimeFilter::Week, TimeFilter::Month, TimeFilter::Year] {
                    items.push(mk(
                        i18n::t(lang, tf.label_key()).to_string(),
                        self.time_filter == tf,
                        MenuAction::SetTimeFilter(tf),
                    ));
                }
            }
            MenuLevel::PlayOptions => {
                items.push(mk(
                    i18n::t(lang, "play_video").to_string(),
                    false,
                    MenuAction::PlayVideo,
                ));
                items.push(mk(
                    i18n::t(lang, "play_audio_only").to_string(),
                    false,
                    MenuAction::PlayAudioOnly,
                ));
            }
            MenuLevel::SearchMode => {
                items.push(mk(
                    i18n::t(lang, "mode_single").to_string(),
                    self.settings.search_mode == "single",
                    MenuAction::SetMode("single"),
                ));
                items.push(mk(
                    i18n::t(lang, "mode_album").to_string(),
                    self.settings.search_mode == "album",
                    MenuAction::SetMode("album"),
                ));
            }
            MenuLevel::Settings => {
                items.push(mk(
                    i18n::t(lang, "menu_folder").to_string(),
                    false,
                    MenuAction::BrowseFolder,
                ));
                items.push(mk(
                    i18n::t(lang, "menu_theme").to_string(),
                    false,
                    MenuAction::Open(MenuLevel::Theme),
                ));
                items.push(mk(
                    i18n::t(lang, "menu_lang").to_string(),
                    false,
                    MenuAction::Open(MenuLevel::Lang),
                ));
                items.push(mk(
                    i18n::t(lang, "menu_audio_output").to_string(),
                    false,
                    MenuAction::Open(MenuLevel::AudioOut),
                ));
            }
            MenuLevel::Theme => {
                for name in ["Terang", "Gelap", "Biru Malam", "Matrix"] {
                    items.push(mk(
                        name.to_string(),
                        self.settings.theme == name,
                        MenuAction::SetTheme(name),
                    ));
                }
            }
            MenuLevel::Lang => {
                items.push(mk(
                    "Indonesia".to_string(),
                    self.settings.lang == "id",
                    MenuAction::SetLang("id"),
                ));
                items.push(mk(
                    "English".to_string(),
                    self.settings.lang == "en",
                    MenuAction::SetLang("en"),
                ));
            }
            MenuLevel::AudioOut => {
                items.push(mk(
                    i18n::t(lang, "audio_output_default").to_string(),
                    self.settings.audio_device_id.is_empty(),
                    MenuAction::SetAudio(String::new(), String::new()),
                ));
                for (id, desc) in &self.audio_devices {
                    items.push(mk(
                        desc.clone(),
                        self.settings.audio_device_id == *id,
                        MenuAction::SetAudio(id.clone(), desc.clone()),
                    ));
                }
            }
            MenuLevel::Format => {
                for name in ["Video (MP4)", "Audio (MP3)", "Audio (WAV)"] {
                    items.push(mk(
                        name.to_string(),
                        self.settings.format == name,
                        MenuAction::SetFormat(name),
                    ));
                }
            }
            MenuLevel::Quality => {
                for q in quality_list(&self.settings.format) {
                    items.push(mk(
                        q.to_string(),
                        self.settings.quality == *q,
                        MenuAction::SetQuality(q.to_string()),
                    ));
                }
            }
            MenuLevel::Pitch => {
                items.push(mk(
                    i18n::pitch_label(lang, 0),
                    self.pitch == 0,
                    MenuAction::SetPitch(0),
                ));
                for v in -6..=6 {
                    if v == 0 {
                        continue;
                    }
                    items.push(mk(
                        i18n::pitch_label(lang, v),
                        self.pitch == v,
                        MenuAction::SetPitch(v),
                    ));
                }
            }
            MenuLevel::Info => {
                items.push(mk(
                    i18n::t(lang, "menu_update").to_string(),
                    false,
                    MenuAction::UpdateCheck,
                ));
                items.push(mk(
                    i18n::t(lang, "menu_help").to_string(),
                    false,
                    MenuAction::Help,
                ));
                items.push(mk(
                    i18n::t(lang, "menu_about").to_string(),
                    false,
                    MenuAction::About,
                ));
                items.push(mk(
                    i18n::t(lang, "menu_donate").to_string(),
                    false,
                    MenuAction::Donate,
                ));
            }
        }
        (title, items)
    }

    fn apply_menu_action(&mut self, ctx: &egui::Context, action: MenuAction) {
        let lang = self.lang().to_string();
        match action {
            MenuAction::Open(level) => {
                if level == MenuLevel::AudioOut {
                    self.refresh_audio_devices();
                }
                // Non-main levels start at the first real entry (index 1), not "Kembali".
                let focus = if level == MenuLevel::Main { 0 } else { 1 };
                self.menu = Some(MenuState { level, focus });
                self.menu_focus_pending = true;
            }
            MenuAction::Back => {
                let level = self.menu.map(|m| m.level).unwrap_or(MenuLevel::Main);
                if level == MenuLevel::Main {
                    self.menu = None;
                    self.refocus_list();
                } else {
                    self.menu = Some(MenuState {
                        level: MenuLevel::Main,
                        focus: 0,
                    });
                    self.menu_focus_pending = true;
                }
            }
            MenuAction::PlayVideo => {
                self.menu = None;
                self.refocus_list();
                self.play_from_main(ctx);
            }
            MenuAction::PlayAudioOnly => {
                self.menu = None;
                self.refocus_list();
                let sel = self.selection();
                let items: Vec<search::SearchItem> = sel
                    .iter()
                    .filter_map(|i| self.results.get(*i))
                    .cloned()
                    .collect();
                let urls: Vec<String> = items
                    .iter()
                    .map(|it| it.url.clone())
                    .filter(|u| !u.trim().is_empty())
                    .collect();
                if !urls.is_empty() {
                    self.record_played(&items);
                    self.play_urls(urls, false, None);
                    return;
                }
                let q = self.query.trim().to_string();
                if !q.is_empty() {
                    self.play_urls(vec![q], false, None);
                }
            }
            MenuAction::CopyLink => {
                self.menu = None;
                let sel = self.selection();
                let urls: Vec<String> = sel
                    .iter()
                    .filter_map(|i| self.results.get(*i))
                    .map(|it| it.url.clone())
                    .filter(|u| !u.trim().is_empty())
                    .collect();
                if !urls.is_empty() {
                    let text = urls.join("\n");
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        let _ = cb.set_text(text.clone());
                    }
                    self.last_clipboard = text.clone();
                    self.last_prompted = text;
                    let msg = i18n::link_copied(&lang).to_string();
                    self.say_status(msg);
                    self.refocus_list();
                }
            }
            MenuAction::SetMode(mode) => {
                self.settings.search_mode = mode.to_string();
                config::save(&self.settings);
                self.menu = None;
                let mode_label = i18n::t(
                    &lang,
                    if mode == "album" { "mode_album" } else { "mode_single" },
                )
                .to_string();
                let msg = i18n::mode_switched(&lang, &mode_label);
                self.say_status(msg);
                self.refocus_list();
            }
            MenuAction::SetTheme(theme) => {
                self.settings.theme = theme.to_string();
                config::save(&self.settings);
                apply_theme(ctx, theme);
                self.menu = None;
                self.refocus_list();
            }
            MenuAction::SetLang(code) => {
                self.settings.lang = code.to_string();
                config::save(&self.settings);
                self.menu = None;
                self.refocus_list();
            }
            MenuAction::SetAudio(id, name) => {
                self.settings.audio_device_id = id.clone();
                self.settings.audio_device_name = if id.is_empty() { String::new() } else { name.clone() };
                config::save(&self.settings);
                self.menu = None;
                let label = if id.is_empty() {
                    i18n::t(&lang, "audio_output_default_short").to_string()
                } else {
                    name
                };
                let msg = i18n::audio_output_changed(&lang, &label);
                self.say_status(msg);
                if let Some(p) = &self.mpv {
                    p.set_audio_device(&id);
                }
                self.refocus_list();
            }
            MenuAction::BrowseFolder => {
                self.menu = None;
                if let Some(dir) = rfd::FileDialog::new()
                    .set_directory(&self.settings.download_path)
                    .pick_folder()
                {
                    let path = dir.to_string_lossy().to_string();
                    self.settings.download_path = path.clone();
                    config::save(&self.settings);
                    let msg = i18n::folder_changed(&lang, &path);
                    self.say_status(msg);
                }
                self.refocus_list();
            }
            MenuAction::SetFormat(fmt) => {
                self.settings.format = fmt.to_string();
                let qlist = quality_list(fmt);
                if !qlist.contains(&self.settings.quality.as_str()) {
                    self.settings.quality = qlist[0].to_string();
                }
                config::save(&self.settings);
                self.menu = None;
                self.refocus_list();
            }
            MenuAction::SetQuality(q) => {
                self.settings.quality = q;
                config::save(&self.settings);
                self.menu = None;
                self.refocus_list();
            }
            MenuAction::SetPitch(v) => {
                self.pitch = v;
                self.menu = None;
                self.refocus_list();
            }
            MenuAction::UpdateCheck => {
                self.menu = None;
                self.refocus_list();
                self.start_update_check(ctx, true);
            }
            MenuAction::Help => {
                self.menu = None;
                let title = i18n::t(&lang, "menu_help").to_string();
                let body = i18n::help_text(&lang).to_string();
                self.open_info(&title, &body);
            }
            MenuAction::About => {
                self.menu = None;
                let title = i18n::t(&lang, "menu_about").to_string();
                let body = i18n::about_text(&lang);
                self.open_info(&title, &body);
            }
            MenuAction::Donate => {
                self.menu = None;
                let title = i18n::t(&lang, "menu_donate").to_string();
                let body = i18n::donate_text(&lang).to_string();
                self.open_info(&title, &body);
            }
            MenuAction::SetSort(mode) => {
                self.sort_mode = mode;
                let n = self.apply_results_view();
                let label = i18n::t(&lang, mode.label_key()).to_string();
                let msg = i18n::sort_applied(&lang, &label, n);
                self.menu = None;
                self.say_status(msg);
            }
            MenuAction::SetTimeFilter(tf) => {
                self.time_filter = tf;
                let n = self.apply_results_view();
                let label = i18n::t(&lang, tf.label_key()).to_string();
                let msg = i18n::filter_applied(&lang, &label, n);
                self.menu = None;
                self.say_status(msg);
            }
            MenuAction::OpenHistory => {
                self.menu = None;
                self.open_history();
            }
        }
    }


    // ===================== PLAYLISTS (Fase 3) =====================

    fn playlist_modal_open(&self) -> bool {
        self.pl_input.is_some()
            || self.pl_confirm.is_some()
            || self.pl_picker.is_some()
            || self.pl_manager.is_some()
    }

    fn pl_default_status(&self, lang: &str, sel_pl: usize) -> String {
        let Some(pl) = self.pl_store.playlists.get(sel_pl) else {
            return i18n::t(lang, "playlist_store_empty").to_string();
        };
        if pl.items.is_empty() {
            i18n::t(lang, "playlist_empty_items").to_string()
        } else {
            i18n::playlist_count_in(lang, &pl.name, pl.items.len())
        }
    }

    fn open_add_to_playlist(&mut self) {
        let lang = self.lang().to_string();
        let has_sel = !self.selection().is_empty();
        if !has_sel {
            let msg = i18n::t(&lang, "playlist_select_first").to_string();
            self.say_status(msg);
            return;
        }
        self.pl_store.reload();
        let hint = if self.pl_store.playlists.is_empty() {
            i18n::t(&lang, "playlist_store_empty").to_string()
        } else {
            String::new()
        };
        self.pl_picker = Some(PlPicker {
            sel: 0,
            focus_pending: true,
            hint,
        });
        self.pl_ids = PlIds::default();
    }

    fn open_playlist_manager(&mut self) {
        let lang = self.lang().to_string();
        self.pl_store.reload();
        let status = self.pl_default_status(&lang, 0);
        self.pl_manager = Some(PlManager {
            sel_pl: 0,
            sel_item: 0,
            focus_pending: true,
            status,
        });
        self.pl_ids = PlIds::default();
    }

    fn pl_close_picker(&mut self) {
        self.pl_picker = None;
        self.pl_input = None;
        self.refocus_list();
    }

    fn pl_close_manager(&mut self) {
        self.pl_manager = None;
        self.pl_input = None;
        self.pl_confirm = None;
        self.refocus_list();
    }

    fn pl_picker_add(&mut self) {
        let lang = self.lang().to_string();
        let Some(sel) = self.pl_picker.as_ref().map(|p| p.sel) else {
            return;
        };
        let Some(pl) = self.pl_store.playlists.get(sel).cloned() else {
            return;
        };
        let idxs = self.selection();
        if idxs.is_empty() {
            let msg = i18n::t(&lang, "playlist_select_first").to_string();
            self.say_status(msg);
            return;
        }
        let mut entries: Vec<playlist::Item> = Vec::new();
        for i in idxs {
            let Some(item) = self.results.get(i).cloned() else {
                continue;
            };
            if item.is_album {
                if item.browse_id.trim().is_empty() {
                    continue;
                }
                entries.push(playlist::Item {
                    kind: "album".to_string(),
                    browse_id: item.browse_id.clone(),
                    title: item.title.clone(),
                    ..Default::default()
                });
            } else if let Some(entry) = playlist::song_from_search(
                &item.title,
                &item.url,
                &item.channel,
                item.duration,
            ) {
                entries.push(entry);
            }
        }
        let mut added = 0usize;
        let mut duplicates = 0usize;
        for entry in entries {
            match self.pl_store.add_item(&pl.id, entry) {
                "added" => added += 1,
                "duplicate" => duplicates += 1,
                _ => {}
            }
        }
        let mut msg = if added == 0 {
            i18n::playlist_nothing_added(&lang).to_string()
        } else {
            i18n::playlist_added(&lang, added, &pl.name)
        };
        if duplicates > 0 {
            msg.push(' ');
            msg.push_str(&i18n::playlist_duplicates(&lang, duplicates, &pl.name));
        }
        self.pl_picker = None;
        self.say_status(msg);
        self.refocus_list();
    }

    fn pl_open_input(&mut self, kind: PlInputKind, initial: String) {
        self.pl_input = Some(PlInput {
            kind,
            text: initial,
            err: String::new(),
            focus_pending: true,
        });
    }

    fn pl_input_cancel(&mut self) {
        self.pl_input = None;
        if let Some(p) = &mut self.pl_picker {
            p.focus_pending = true;
        }
        if let Some(m) = &mut self.pl_manager {
            m.focus_pending = true;
        }
    }

    fn pl_submit_input(&mut self) {
        let Some(inp) = self.pl_input.take() else {
            return;
        };
        let lang = self.lang().to_string();
        let store_err = |lang: &str| i18n::playlist_save_failed(lang, "gagal menulis file");
        match inp.kind {
            PlInputKind::NewPicker | PlInputKind::NewManager => {
                match self.pl_store.create(&inp.text) {
                    Ok(pl) => {
                        let msg = i18n::playlist_created(&lang, &pl.name);
                        if inp.kind == PlInputKind::NewPicker {
                            if let Some(p) = &mut self.pl_picker {
                                if let Some(idx) = self
                                    .pl_store
                                    .playlists
                                    .iter()
                                    .position(|x| x.id == pl.id)
                                {
                                    p.sel = idx;
                                }
                                p.hint = msg.clone();
                                p.focus_pending = true;
                            }
                        } else if let Some(m) = &mut self.pl_manager {
                            if let Some(idx) = self
                                .pl_store
                                .playlists
                                .iter()
                                .position(|x| x.id == pl.id)
                            {
                                m.sel_pl = idx;
                                m.sel_item = 0;
                            }
                            m.status = msg.clone();
                            m.focus_pending = true;
                        }
                        self.speak(&msg);
                    }
                    Err(code) => {
                        let msg = if code == "save" {
                            store_err(&lang)
                        } else {
                            i18n::playlist_name_error(&lang, code)
                        };
                        self.speak(&msg);
                        if let Some(existing) = self.pl_input.as_mut() {
                            existing.err = msg;
                            existing.focus_pending = true;
                        } else {
                            self.pl_input = Some(PlInput {
                                kind: inp.kind,
                                text: inp.text,
                                err: msg,
                                focus_pending: true,
                            });
                        }
                    }
                }
            }
            PlInputKind::Rename => {
                let pid = self
                    .pl_manager
                    .as_ref()
                    .and_then(|m| self.pl_store.playlists.get(m.sel_pl))
                    .map(|p| p.id.clone());
                let Some(pid) = pid else {
                    return;
                };
                match self.pl_store.rename(&pid, &inp.text) {
                    Ok(true) => {
                        let new_name = self
                            .pl_store
                            .get(&pid)
                            .map(|p| p.name.clone())
                            .unwrap_or_default();
                        let msg = i18n::playlist_renamed(&lang, &new_name);
                        if let Some(m) = &mut self.pl_manager {
                            m.status = msg.clone();
                            m.focus_pending = true;
                        }
                        self.speak(&msg);
                    }
                    Ok(false) => {}
                    Err(code) => {
                        let msg = if code == "save" {
                            store_err(&lang)
                        } else {
                            i18n::playlist_name_error(&lang, code)
                        };
                        self.speak(&msg);
                        self.pl_input = Some(PlInput {
                            kind: inp.kind,
                            text: inp.text,
                            err: msg,
                            focus_pending: true,
                        });
                    }
                }
            }
        }
    }

    fn pl_confirm_delete(&mut self) {
        let lang = self.lang().to_string();
        let Some(c) = self.pl_confirm.take() else {
            return;
        };
        if self.pl_store.delete(&c.pid) {
            let msg = i18n::playlist_deleted(&lang, &c.name);
            if let Some(m) = &mut self.pl_manager {
                let n = self.pl_store.playlists.len();
                if n == 0 {
                    m.sel_pl = 0;
                } else if m.sel_pl >= n {
                    m.sel_pl = n - 1;
                }
                m.sel_item = 0;
                m.status = msg.clone();
                m.focus_pending = true;
            }
            self.say_status(msg);
        }
    }

    fn pl_mgr_move(&mut self, delta: i32) {
        let lang = self.lang().to_string();
        let Some(m) = self.pl_manager.as_ref() else {
            return;
        };
        let Some(pl) = self.pl_store.playlists.get(m.sel_pl).cloned() else {
            return;
        };
        let Some(m) = self.pl_manager.as_mut() else {
            return;
        };
        let row = m.sel_item;
        if self.pl_store.move_item(&pl.id, row, delta) {
            let new_row = (row as i32 + delta) as usize;
            let total = pl.items.len();
            let mut msg = i18n::playlist_item_moved(&lang, new_row + 1, total);
            if let Some(m) = self.pl_manager.as_mut() {
                m.sel_item = new_row;
                m.status = msg.clone();
            }
            self.speak(&msg);
        }
    }

    fn pl_mgr_remove(&mut self) {
        let lang = self.lang().to_string();
        let Some(m) = self.pl_manager.as_ref() else {
            return;
        };
        let Some(pl) = self.pl_store.playlists.get(m.sel_pl).cloned() else {
            return;
        };
        let row = m.sel_item;
        if self.pl_store.remove_item(&pl.id, row) {
            let left = pl.items.len().saturating_sub(1);
            let new_row = if left == 0 { 0 } else { row.min(left - 1) };
            let msg = if left > 0 {
                i18n::playlist_item_removed(&lang, left)
            } else {
                i18n::t(&lang, "playlist_empty_items").to_string()
            };
            if let Some(m) = &mut self.pl_manager {
                m.sel_item = new_row;
                m.status = msg.clone();
                m.focus_pending = true;
            }
            self.speak(&msg);
        }
    }

    fn pl_mgr_play(&mut self, single: bool) {
        let lang = self.lang().to_string();
        let Some(m) = self.pl_manager.as_ref() else {
            return;
        };
        let Some(pl) = self.pl_store.playlists.get(m.sel_pl).cloned() else {
            return;
        };
        if pl.items.is_empty() {
            let msg = i18n::t(&lang, "playlist_empty_items").to_string();
            if let Some(m) = &mut self.pl_manager {
                m.status = msg.clone();
            }
            self.speak(&msg);
            return;
        }
        let entries: Vec<playlist::Item> = if single {
            pl.items
                .get(m.sel_item)
                .cloned()
                .into_iter()
                .collect()
        } else {
            pl.items.clone()
        };
        if entries.is_empty() {
            return;
        }
        let mut urls: Vec<String> = Vec::new();
        for entry in &entries {
            if entry.kind == "album" {
                if let Ok(pid) = crate::ytmusic::album_playlist_id(&entry.browse_id) {
                    urls.push(format!("https://music.youtube.com/playlist?list={pid}"));
                }
            } else if let Some(u) = playlist::song_url(entry) {
                urls.push(u);
            }
        }
        if urls.is_empty() {
            let detail = if lang == "en" {
                "playlist has no playable songs"
            } else {
                "playlist tidak memiliki lagu yang bisa diputar"
            };
            let msg = i18n::playlist_play_failed(&lang, detail);
            if let Some(m) = &mut self.pl_manager {
                m.status = msg.clone();
            }
            self.speak(&msg);
            return;
        }
        let played_at = history::now_unix();
        let hist: Vec<history::Entry> = entries
            .iter()
            .filter_map(|entry| {
                if entry.kind == "album" {
                    let pid = crate::ytmusic::album_playlist_id(&entry.browse_id).ok()?;
                    Some(history::Entry {
                        kind: "album".to_string(),
                        title: entry.title.clone(),
                        url: format!("https://music.youtube.com/playlist?list={pid}"),
                        channel: String::new(),
                        duration: None,
                        played_at,
                    })
                } else {
                    let u = playlist::song_url(entry)?;
                    Some(history::Entry {
                        kind: "song".to_string(),
                        title: entry.title.clone(),
                        url: u,
                        channel: entry.channel.clone(),
                        duration: entry.duration,
                        played_at,
                    })
                }
            })
            .collect();
        self.history.add_many(hist);
        let msg = i18n::playing_playlist(&lang, &pl.name);
        self.speak(&msg);
        let label = format!("playlist:{}", pl.name);
        self.play_urls(urls, true, Some(&label));
    }

    fn pl_manager_open_delete_confirm(&mut self) {
        let Some(m) = self.pl_manager.as_ref() else {
            return;
        };
        let Some(pl) = self.pl_store.playlists.get(m.sel_pl).cloned() else {
            return;
        };
        self.pl_confirm = Some(PlConfirm {
            pid: pl.id.clone(),
            name: pl.name.clone(),
            count: pl.items.len(),
            focus_pending: true,
        });
    }

    fn pl_manager_current(&self) -> Option<playlist::Playlist> {
        let m = self.pl_manager.as_ref()?;
        self.pl_store.playlists.get(m.sel_pl).cloned()
    }

    /// Keyboard handling for playlist dialogs. Returns true when a playlist
    /// dialog is open (caller stops processing main-window keys).
    fn handle_playlist_keys(&mut self, ctx: &egui::Context) -> bool {
        if !self.playlist_modal_open() {
            return false;
        }
        let lang_for_status = self.lang().to_string();
        let (esc, enter, space, up, down, tab, shift, alt, ctrl) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::Tab),
                i.modifiers.shift,
                i.modifiers.alt,
                i.modifiers.command,
            )
        });
        let focused = ctx.memory(|m| m.focused());
        // egui already turned Tab/Arrows into a spatial focus direction during
        // begin_pass; cancel it so only our explicit focus moves apply.
        if esc || enter || space || up || down || tab {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }

        // ---- overlay: name input ----
        if self.pl_input.is_some() {
            let in_id = self.pl_ids.input;
            let ok_id = self.pl_ids.input_ok;
            let cancel_id = self.pl_ids.input_cancel;
            if esc {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Escape]));
                self.pl_input_cancel();
                return true;
            }
            if tab {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Tab]));
                let order = [in_id, ok_id, cancel_id];
                let cur = order.iter().position(|x| *x == focused).unwrap_or(0);
                let n = order.len();
                let next = if shift { (cur + n - 1) % n } else { (cur + 1) % n };
                if let Some(id) = order[next] {
                    focus_widget(ctx, id);
                }
                return true;
            }
            if enter {
                let on_ok = focused == ok_id || focused == in_id || focused.is_none();
                let on_cancel = focused == cancel_id;
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Enter]));
                if on_cancel {
                    self.pl_input_cancel();
                } else if on_ok {
                    self.pl_submit_input();
                }
                return true;
            }
            return true;
        }

        // ---- overlay: delete confirmation ----
        if self.pl_confirm.is_some() {
            let yes_id = self.pl_ids.confirm_yes;
            let no_id = self.pl_ids.confirm_no;
            if esc {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Escape]));
                self.pl_confirm = None;
                if let Some(m) = &mut self.pl_manager {
                    m.focus_pending = true;
                }
                return true;
            }
            if tab {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Tab]));
                let order = [no_id, yes_id];
                let cur = order.iter().position(|x| *x == focused).unwrap_or(0);
                let next = if shift { (cur + 1) % 2 } else { (cur + 1) % 2 };
                if let Some(id) = order[next] {
                    focus_widget(ctx, id);
                }
                return true;
            }
            if enter || space {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Enter, egui::Key::Space]));
                if focused == yes_id {
                    self.pl_confirm_delete();
                } else {
                    self.pl_confirm = None;
                    if let Some(m) = &mut self.pl_manager {
                        m.focus_pending = true;
                    }
                }
                return true;
            }
            return true;
        }

        // ---- picker dialog ----
        if self.pl_picker.is_some() {
            let list_n = self.pl_store.playlists.len();
            if esc {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Escape]));
                self.pl_close_picker();
                return true;
            }
            let in_list = focused
                .map(|f| self.pl_ids.picker_list.contains(&f))
                .unwrap_or(false);
            if (down || up) && in_list && list_n > 0 {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::ArrowDown, egui::Key::ArrowUp]));
                if let Some(p) = self.pl_picker.as_mut() {
                    if down {
                        p.sel = (p.sel + 1).min(list_n - 1);
                    } else {
                        p.sel = p.sel.saturating_sub(1);
                    }
                    if let Some(id) = self.pl_ids.picker_list.get(p.sel) {
                        focus_widget(ctx, *id);
                    }
                }
                return true;
            }
            if enter || space {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Enter, egui::Key::Space]));
                if in_list && list_n > 0 {
                    self.pl_picker_add();
                } else if focused.is_some() && focused == self.pl_ids.picker_new {
                    self.pl_open_input(PlInputKind::NewPicker, String::new());
                } else if focused.is_some() && focused == self.pl_ids.picker_add {
                    self.pl_picker_add();
                } else if focused.is_some() && focused == self.pl_ids.picker_cancel {
                    self.pl_close_picker();
                }
                return true;
            }
            if tab {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Tab]));
                let mut order: Vec<egui::Id> = self.pl_ids.picker_list.clone();
                let mut next: Vec<egui::Id> = Vec::new();
                if let Some(id) = self.pl_ids.picker_new {
                    next.push(id);
                }
                if list_n > 0 {
                    if let Some(id) = self.pl_ids.picker_add {
                        next.push(id);
                    }
                }
                if let Some(id) = self.pl_ids.picker_cancel {
                    next.push(id);
                }
                if order.is_empty() {
                    order = next.clone();
                    next.clear();
                }
                let mut all = order;
                all.extend(next);
                if !all.is_empty() {
                    let cur = all.iter().position(|x| Some(*x) == focused);
                    let idx = match cur {
                        Some(i) => {
                            if shift {
                                (i + all.len() - 1) % all.len()
                            } else {
                                (i + 1) % all.len()
                            }
                        }
                        None => 0,
                    };
                    focus_widget(ctx, all[idx]);
                }
                return true;
            }
            return true;
        }

        // ---- manager dialog ----
        if let Some(mgr) = &self.pl_manager {
            let total_pl = self.pl_store.playlists.len();
            let item_count = self
                .pl_store
                .playlists
                .get(mgr.sel_pl)
                .map(|p| p.items.len())
                .unwrap_or(0);
            let has_pl = total_pl > 0 && mgr.sel_pl < total_pl;
            let has_items = has_pl && item_count > 0;
            let sel_item = mgr.sel_item;
            let sel_pl = mgr.sel_pl;
            if esc {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Escape]));
                self.pl_close_manager();
                return true;
            }
            let in_pl = focused
                .map(|f| self.pl_ids.mgr_pl.contains(&f))
                .unwrap_or(false);
            let in_items = focused
                .map(|f| self.pl_ids.mgr_items.contains(&f))
                .unwrap_or(false);
            if (up || down) && !alt && (in_pl || in_items) {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::ArrowUp, egui::Key::ArrowDown]));
                if in_pl && total_pl > 0 {
                    let mut new_sel = if down {
                        (sel_pl + 1).min(total_pl - 1)
                    } else {
                        sel_pl.saturating_sub(1)
                    };
                    if new_sel != sel_pl {
                        let new_status = self.pl_default_status(&lang_for_status, new_sel);
                        if let Some(m) = self.pl_manager.as_mut() {
                            m.sel_pl = new_sel;
                            m.sel_item = 0;
                            m.status = new_status;
                        }
                        if let Some(id) = self.pl_ids.mgr_pl.get(new_sel) {
                            focus_widget(ctx, *id);
                        }
                    }
                } else if in_items && item_count > 0 {
                    let mut new_item = if down {
                        (sel_item + 1).min(item_count - 1)
                    } else {
                        sel_item.saturating_sub(1)
                    };
                    if let Some(m) = self.pl_manager.as_mut() {
                        m.sel_item = new_item;
                    }
                    if let Some(id) = self.pl_ids.mgr_items.get(new_item) {
                        focus_widget(ctx, *id);
                    }
                }
                return true;
            }
            if alt && (up || down) && in_items && item_count > 0 {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::ArrowUp, egui::Key::ArrowDown]));
                let delta = if down { 1 } else { -1 };
                self.pl_mgr_move(delta);
                let new_row = self.pl_manager.as_ref().map(|m| m.sel_item).unwrap_or(0);
                if let Some(id) = self.pl_ids.mgr_items.get(new_row) {
                    focus_widget(ctx, *id);
                }
                return true;
            }
            if (enter || space) && !ctrl {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Enter, egui::Key::Space]));
                if ctrl {
                    // unreachable, kept for clarity
                } else if in_pl {
                    if let Some(id) = self.pl_ids.mgr_items.get(0) {
                        focus_widget(ctx, *id);
                    }
                } else if in_items && has_items {
                    self.pl_mgr_play(true);
                } else if focused.is_some() && focused == self.pl_ids.mgr_single {
                    if has_items {
                        self.pl_mgr_play(true);
                    }
                } else if focused.is_some() && focused == self.pl_ids.mgr_all {
                    if has_items {
                        self.pl_mgr_play(false);
                    }
                } else if focused.is_some() && focused == self.pl_ids.mgr_new {
                    self.pl_open_input(PlInputKind::NewManager, String::new());
                } else if focused.is_some() && focused == self.pl_ids.mgr_up {
                    if has_items && sel_item > 0 {
                        self.pl_mgr_move(-1);
                    }
                } else if focused.is_some() && focused == self.pl_ids.mgr_down {
                    if has_items && sel_item + 1 < item_count {
                        self.pl_mgr_move(1);
                    }
                } else if focused.is_some() && focused == self.pl_ids.mgr_remove {
                    if has_items {
                        self.pl_mgr_remove();
                    }
                } else if focused.is_some() && focused == self.pl_ids.mgr_rename {
                    if let Some(pl) = self.pl_manager_current() {
                        self.pl_open_input(PlInputKind::Rename, pl.name);
                    }
                } else if focused.is_some() && focused == self.pl_ids.mgr_delete {
                    if has_pl {
                        self.pl_manager_open_delete_confirm();
                    }
                } else if focused.is_some() && focused == self.pl_ids.mgr_close {
                    self.pl_close_manager();
                }
                return true;
            }
            if ctrl && enter && in_items && has_items {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Enter]));
                self.pl_mgr_play(true);
                return true;
            }
            if tab {
                ctx.input_mut(|i| consume_keys(i, &[egui::Key::Tab]));
                let mut all: Vec<egui::Id> = Vec::new();
                if total_pl > 0 {
                    if let Some(id) = self.pl_ids.mgr_pl.get(sel_pl) {
                        all.push(*id);
                    }
                }
                if has_items {
                    if let Some(id) = self.pl_ids.mgr_items.get(sel_item) {
                        all.push(*id);
                    }
                }
                let has_pl_flags = has_pl;
                let mut push_if = |slot: Option<egui::Id>, enabled: bool, v: &mut Vec<egui::Id>| {
                    if enabled {
                        if let Some(id) = slot {
                            v.push(id);
                        }
                    }
                };
                push_if(self.pl_ids.mgr_single, has_items, &mut all);
                push_if(self.pl_ids.mgr_all, has_items, &mut all);
                push_if(self.pl_ids.mgr_new, true, &mut all);
                push_if(self.pl_ids.mgr_up, has_items && sel_item > 0, &mut all);
                push_if(
                    self.pl_ids.mgr_down,
                    has_items && sel_item + 1 < item_count,
                    &mut all,
                );
                push_if(self.pl_ids.mgr_remove, has_items, &mut all);
                push_if(self.pl_ids.mgr_rename, has_pl_flags, &mut all);
                push_if(self.pl_ids.mgr_delete, has_pl_flags, &mut all);
                push_if(self.pl_ids.mgr_close, true, &mut all);
                if !all.is_empty() {
                    let cur = all.iter().position(|x| Some(*x) == focused);
                    let idx = match cur {
                        Some(i) => {
                            if shift {
                                (i + all.len() - 1) % all.len()
                            } else {
                                (i + 1) % all.len()
                            }
                        }
                        None => 0,
                    };
                    focus_widget(ctx, all[idx]);
                }
                return true;
            }
            return true;
        }
        true
    }

    fn draw_playlist_dialogs(&mut self, ctx: &egui::Context, lang: &str) {
        // ---------- picker ----------
        if let Some(pk) = self.pl_picker.as_ref() {
            let playlists = self.pl_store.playlists.clone();
            let sel = pk.sel;
            let hint = pk.hint.clone();
            let mut click_sel: Option<usize> = None;
            let mut dbl_add = false;
            let mut new_click = false;
            let mut add_click = false;
            let mut cancel_click = false;
            let list_label = i18n::t(lang, "playlist_picker_label").to_string();
            let mut list_ids: Vec<egui::Id> = Vec::new();
            let mut new_id = None;
            let mut add_id = None;
            let mut cancel_id = None;
            let _ = egui::Modal::new(egui::Id::new("pl_picker")).show(ctx, |ui| {
                ui.set_min_width(460.0);
                ui.heading(i18n::t(lang, "playlist_picker_title"));
                ui.label(&list_label);
                ui.add_space(4.0);
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .accessibility_role(egui::Role::List)
                        .accessibility_label(list_label.clone()),
                    |ui| {
                        egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                            for (i, pl) in playlists.iter().enumerate() {
                                let label = i18n::playlist_label(lang, &pl.name, pl.items.len());
                                let is_sel = i == sel;
                                let resp = ui.selectable_label(is_sel, &label);
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::ListItem,
                                        true,
                                        label.clone(),
                                    )
                                });
                                ui.ctx().accesskit_node_builder(resp.id, |node| {
                                    node.set_selected(is_sel);
                                });
                                list_ids.push(resp.id);
                                if resp.clicked() {
                                    click_sel = Some(i);
                                }
                                if resp.double_clicked() {
                                    click_sel = Some(i);
                                    dbl_add = true;
                                }
                            }
                        });
                    },
                );
                if !hint.is_empty() {
                    ui.add_space(4.0);
                    ui.label(&hint);
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let b = ui
                        .push_id("pl_picker_new", |ui| {
                            ui.add(egui::Button::new(i18n::t(lang, "playlist_new_btn")))
                        })
                        .inner;
                    new_id = Some(b.id);
                    if b.clicked() {
                        new_click = true;
                    }
                    let b = ui
                        .push_id("pl_picker_add", |ui| {
                            ui.add_enabled(
                                !playlists.is_empty(),
                                egui::Button::new(i18n::t(lang, "playlist_add_ok")),
                            )
                        })
                        .inner;
                    add_id = Some(b.id);
                    if b.clicked() {
                        add_click = true;
                    }
                    let b = ui
                        .push_id("pl_picker_cancel", |ui| {
                            ui.add(egui::Button::new(i18n::t(lang, "playlist_cancel")))
                        })
                        .inner;
                    cancel_id = Some(b.id);
                    if b.clicked() {
                        cancel_click = true;
                    }
                });
            });
            self.pl_ids.picker_list = list_ids;
            self.pl_ids.picker_new = new_id;
            self.pl_ids.picker_add = add_id;
            self.pl_ids.picker_cancel = cancel_id;
            let pending = pk.focus_pending;
            if pending {
                let target = self
                    .pl_ids
                    .picker_list
                    .get(sel)
                    .copied()
                    .or(new_id);
                if let Some(id) = target {
                    focus_widget(ctx, id);
                }
                if let Some(p) = self.pl_picker.as_mut() {
                    p.focus_pending = false;
                }
            }
            if let Some(i) = click_sel {
                if let Some(p) = self.pl_picker.as_mut() {
                    p.sel = i;
                }
            }
            if new_click {
                self.pl_open_input(PlInputKind::NewPicker, String::new());
            } else if add_click || dbl_add {
                self.pl_picker_add();
            } else if cancel_click {
                self.pl_close_picker();
            }
        }

        // ---------- manager ----------
        if let Some(mgr) = self.pl_manager.as_ref() {
            if self.pl_picker.is_none() {
                let playlists = self.pl_store.playlists.clone();
                let sel_pl = mgr.sel_pl.min(playlists.len().saturating_sub(1));
                let sel_item = mgr.sel_item;
                let status = mgr.status.clone();
                let mut click_pl: Option<usize> = None;
                let mut click_item: Option<usize> = None;
                let mut dbl_item = false;
                let mut act_single = false;
                let mut act_all = false;
                let mut act_new = false;
                let mut act_close = false;
                let mut act_up = false;
                let mut act_down = false;
                let mut act_remove = false;
                let mut act_rename = false;
                let mut act_delete = false;
                let mut pl_ids: Vec<egui::Id> = Vec::new();
                let mut item_ids: Vec<egui::Id> = Vec::new();
                let mut single_id = None;
                let mut all_id = None;
                let mut new_id = None;
                let mut close_id = None;
                let mut up_id = None;
                let mut down_id = None;
                let mut remove_id = None;
                let mut rename_id = None;
                let mut delete_id = None;
                let pl_items: Vec<playlist::Item> = playlists
                    .get(sel_pl)
                    .map(|p| p.items.clone())
                    .unwrap_or_default();
                let has_pl = !playlists.is_empty();
                let has_items = !pl_items.is_empty();
                let pl_label = i18n::t(lang, "playlist_list_label").to_string();
                let items_label = i18n::t(lang, "playlist_items_label").to_string();
                let _ = egui::Modal::new(egui::Id::new("pl_manager")).show(ctx, |ui| {
                    ui.set_min_width(760.0);
                    ui.heading(i18n::t(lang, "playlist_manager_title"));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(&pl_label);
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .accessibility_role(egui::Role::List)
                                    .accessibility_label(pl_label.clone()),
                                |ui| {
                                    egui::ScrollArea::vertical()
                                        .id_salt("pl_mgr_list")
                                        .max_height(260.0)
                                        .min_scrolled_height(200.0)
                                        .show(ui, |ui| {
                                            ui.set_min_width(300.0);
                                            for (i, pl) in playlists.iter().enumerate() {
                                                let label = i18n::playlist_label(
                                                    lang,
                                                    &pl.name,
                                                    pl.items.len(),
                                                );
                                                let is_sel = i == sel_pl;
                                                let resp = ui.selectable_label(is_sel, &label);
                                                resp.widget_info(|| {
                                                    egui::WidgetInfo::labeled(
                                                        egui::Role::ListItem,
                                                        true,
                                                        label.clone(),
                                                    )
                                                });
                                                ui.ctx().accesskit_node_builder(
                                                    resp.id,
                                                    |node| {
                                                        node.set_selected(is_sel);
                                                    },
                                                );
                                                pl_ids.push(resp.id);
                                                if resp.clicked() {
                                                    click_pl = Some(i);
                                                }
                                            }
                                        });
                                },
                            );
                        });
                        ui.separator();
                        ui.vertical(|ui| {
                            ui.label(&items_label);
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .accessibility_role(egui::Role::List)
                                    .accessibility_label(items_label.clone()),
                                |ui| {
                                    egui::ScrollArea::vertical()
                                        .id_salt("pl_mgr_items")
                                        .max_height(260.0)
                                        .min_scrolled_height(200.0)
                                        .show(ui, |ui| {
                                            ui.set_min_width(360.0);
                                            for (i, entry) in pl_items.iter().enumerate() {
                                                let label = if entry.kind == "album" {
                                                    if entry.track_count > 0 {
                                                        i18n::playlist_album_item(
                                                            lang,
                                                            &entry.title,
                                                            entry.track_count,
                                                        )
                                                    } else {
                                                        i18n::playlist_album_item_unknown(
                                                            lang, &entry.title,
                                                        )
                                                    }
                                                } else {
                                                    entry.title.clone()
                                                };
                                                let label = format!("{}. {}", i + 1, label);
                                                let is_sel = i == sel_item;
                                                let resp = ui.selectable_label(is_sel, &label);
                                                resp.widget_info(|| {
                                                    egui::WidgetInfo::labeled(
                                                        egui::Role::ListItem,
                                                        true,
                                                        label.clone(),
                                                    )
                                                });
                                                ui.ctx().accesskit_node_builder(
                                                    resp.id,
                                                    |node| {
                                                        node.set_selected(is_sel);
                                                    },
                                                );
                                                item_ids.push(resp.id);
                                                if resp.clicked() {
                                                    click_item = Some(i);
                                                }
                                                if resp.double_clicked() {
                                                    click_item = Some(i);
                                                    dbl_item = true;
                                                }
                                            }
                                        });
                                },
                            );
                        });
                    });
                    if !status.is_empty() {
                        ui.add_space(2.0);
                        ui.label(&status);
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let b = ui
                            .push_id("pl_mgr_single", |ui| {
                                ui.add_enabled(
                                    has_items,
                                    egui::Button::new(i18n::t(lang, "playlist_play_single")),
                                )
                            })
                            .inner;
                        single_id = Some(b.id);
                        if b.clicked() {
                            act_single = true;
                        }
                        let b = ui
                            .push_id("pl_mgr_all", |ui| {
                                ui.add_enabled(
                                    has_items,
                                    egui::Button::new(i18n::t(lang, "playlist_play_all")),
                                )
                            })
                            .inner;
                        all_id = Some(b.id);
                        if b.clicked() {
                            act_all = true;
                        }
                        let b = ui
                            .push_id("pl_mgr_new", |ui| {
                                ui.add(egui::Button::new(i18n::t(lang, "playlist_new_btn")))
                            })
                            .inner;
                        new_id = Some(b.id);
                        if b.clicked() {
                            act_new = true;
                        }
                        let b = ui
                            .push_id("pl_mgr_close", |ui| {
                                ui.add(egui::Button::new(i18n::t(lang, "playlist_close")))
                            })
                            .inner;
                        close_id = Some(b.id);
                        if b.clicked() {
                            act_close = true;
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let b = ui
                            .push_id("pl_mgr_up", |ui| {
                                ui.add_enabled(
                                    has_items && sel_item > 0,
                                    egui::Button::new(i18n::t(lang, "playlist_move_up")),
                                )
                            })
                            .inner;
                        up_id = Some(b.id);
                        if b.clicked() {
                            act_up = true;
                        }
                        let b = ui
                            .push_id("pl_mgr_down", |ui| {
                                ui.add_enabled(
                                    has_items && sel_item + 1 < pl_items.len(),
                                    egui::Button::new(i18n::t(lang, "playlist_move_down")),
                                )
                            })
                            .inner;
                        down_id = Some(b.id);
                        if b.clicked() {
                            act_down = true;
                        }
                        let b = ui
                            .push_id("pl_mgr_remove", |ui| {
                                ui.add_enabled(
                                    has_items,
                                    egui::Button::new(i18n::t(lang, "playlist_remove_item")),
                                )
                            })
                            .inner;
                        remove_id = Some(b.id);
                        if b.clicked() {
                            act_remove = true;
                        }
                        let b = ui
                            .push_id("pl_mgr_rename", |ui| {
                                ui.add_enabled(
                                    has_pl,
                                    egui::Button::new(i18n::t(lang, "playlist_rename_btn")),
                                )
                            })
                            .inner;
                        rename_id = Some(b.id);
                        if b.clicked() {
                            act_rename = true;
                        }
                        let b = ui
                            .push_id("pl_mgr_delete", |ui| {
                                ui.add_enabled(
                                    has_pl,
                                    egui::Button::new(i18n::t(lang, "playlist_delete_btn")),
                                )
                            })
                            .inner;
                        delete_id = Some(b.id);
                        if b.clicked() {
                            act_delete = true;
                        }
                    });
                });
                self.pl_ids.mgr_pl = pl_ids;
                self.pl_ids.mgr_items = item_ids;
                self.pl_ids.mgr_single = single_id;
                self.pl_ids.mgr_all = all_id;
                self.pl_ids.mgr_new = new_id;
                self.pl_ids.mgr_close = close_id;
                self.pl_ids.mgr_up = up_id;
                self.pl_ids.mgr_down = down_id;
                self.pl_ids.mgr_remove = remove_id;
                self.pl_ids.mgr_rename = rename_id;
                self.pl_ids.mgr_delete = delete_id;
                let pending = mgr.focus_pending;
                if pending {
                    let target = self
                        .pl_ids
                        .mgr_pl
                        .get(sel_pl)
                        .copied()
                        .or(new_id);
                    if let Some(id) = target {
                        focus_widget(ctx, id);
                    }
                    if let Some(m) = self.pl_manager.as_mut() {
                        m.focus_pending = false;
                    }
                }
                if let Some(i) = click_pl {
                    let st = self.pl_default_status(lang, i);
                    if let Some(m) = self.pl_manager.as_mut() {
                        m.sel_pl = i;
                        m.sel_item = 0;
                        m.status = st;
                    }
                }
                if let Some(i) = click_item {
                    if let Some(m) = self.pl_manager.as_mut() {
                        m.sel_item = i;
                    }
                }
                if dbl_item {
                    self.pl_mgr_play(true);
                } else if act_single {
                    self.pl_mgr_play(true);
                } else if act_all {
                    self.pl_mgr_play(false);
                } else if act_new {
                    self.pl_open_input(PlInputKind::NewManager, String::new());
                } else if act_up {
                    self.pl_mgr_move(-1);
                } else if act_down {
                    self.pl_mgr_move(1);
                } else if act_remove {
                    self.pl_mgr_remove();
                } else if act_rename {
                    if let Some(pl) = self.pl_manager_current() {
                        self.pl_open_input(PlInputKind::Rename, pl.name);
                    }
                } else if act_delete {
                    self.pl_manager_open_delete_confirm();
                } else if act_close {
                    self.pl_close_manager();
                }
            }
        }

        // ---------- input overlay (topmost) ----------
        if self.pl_input.is_some() {
            let kind = self.pl_input.as_ref().unwrap().kind;
            let title = match kind {
                PlInputKind::NewPicker | PlInputKind::NewManager => {
                    i18n::t(lang, "playlist_new_title").to_string()
                }
                PlInputKind::Rename => i18n::playlist_rename_title(lang).to_string(),
            };
            let mut ok_click = false;
            let mut cancel_click = false;
            let mut in_id = None;
            let mut ok_id = None;
            let mut cancel_id = None;
            {
                let inp = self.pl_input.as_mut().unwrap();
                let err = inp.err.clone();
                let _ = egui::Modal::new(egui::Id::new("pl_input")).show(ctx, |ui| {
                    ui.set_min_width(420.0);
                    ui.heading(&title);
                    ui.add_space(4.0);
                    ui.label(i18n::t(lang, "playlist_name_label"));
                    let te = egui::TextEdit::singleline(&mut inp.text)
                        .id(egui::Id::new("pl_input_edit"))
                        .desired_width(400.0);
                    let resp = ui.add(te);
                    ui.ctx().accesskit_node_builder(resp.id, |node| {
                        node.set_label(i18n::t(lang, "playlist_name_label").to_string());
                    });
                    in_id = Some(resp.id);
                    if !err.is_empty() {
                        ui.add_space(2.0);
                        ui.label(&err);
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let b = ui
                            .push_id("pl_input_ok", |ui| {
                                ui.add(egui::Button::new(i18n::t(lang, "playlist_ok")))
                            })
                            .inner;
                        ok_id = Some(b.id);
                        if b.clicked() {
                            ok_click = true;
                        }
                        let b = ui
                            .push_id("pl_input_cancel", |ui| {
                                ui.add(egui::Button::new(i18n::t(lang, "playlist_cancel")))
                            })
                            .inner;
                        cancel_id = Some(b.id);
                        if b.clicked() {
                            cancel_click = true;
                        }
                    });
                });
            }
            // gather ids / focus outside borrow
            let (iid, oid, cid) = (in_id, ok_id, cancel_id);
            self.pl_ids.input = iid;
            self.pl_ids.input_ok = oid;
            self.pl_ids.input_cancel = cid;
            if self.pl_input.as_ref().map(|i| i.focus_pending).unwrap_or(false) {
                if let Some(id) = iid {
                    focus_widget(ctx, id);
                }
                if let Some(i) = self.pl_input.as_mut() {
                    i.focus_pending = false;
                }
            }
            if ok_click {
                self.pl_submit_input();
            } else if cancel_click {
                self.pl_input_cancel();
            }
        }

        // ---------- delete confirmation overlay ----------
        if let Some(c) = self.pl_confirm.as_ref() {
            let body = i18n::playlist_delete_confirm(lang, &c.name, c.count);
            let mut yes_click = false;
            let mut no_click = false;
            let mut yes_id = None;
            let mut no_id = None;
            let pending = c.focus_pending;
            let _ = egui::Modal::new(egui::Id::new("pl_confirm")).show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.heading(i18n::t(lang, "playlist_delete_title"));
                ui.add_space(4.0);
                ui.label(&body);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let b = ui
                        .push_id("pl_confirm_yes", |ui| {
                            ui.add(egui::Button::new(i18n::t(lang, "playlist_ok")))
                        })
                        .inner;
                    yes_id = Some(b.id);
                    if b.clicked() {
                        yes_click = true;
                    }
                    let b = ui
                        .push_id("pl_confirm_no", |ui| {
                            ui.add(egui::Button::new(i18n::t(lang, "playlist_no")))
                        })
                        .inner;
                    no_id = Some(b.id);
                    if b.clicked() {
                        no_click = true;
                    }
                });
            });
            self.pl_ids.confirm_yes = yes_id;
            self.pl_ids.confirm_no = no_id;
            if pending {
                if let Some(id) = no_id {
                    focus_widget(ctx, id);
                }
                if let Some(c) = self.pl_confirm.as_mut() {
                    c.focus_pending = false;
                }
            }
            if yes_click {
                self.pl_confirm_delete();
            } else if no_click {
                self.pl_confirm = None;
                if let Some(m) = &mut self.pl_manager {
                    m.focus_pending = true;
                }
            }
        }
    }

    fn poll_clipboard(&mut self, ctx: &egui::Context) {
        if self.playlist_modal_open() || self.hist_ui.is_some() || self.update_dialog.is_some() {
            return;
        }
        if self.last_clip_poll.elapsed() < Duration::from_millis(450) {
            return;
        }
        self.last_clip_poll = Instant::now();
        if self.clip_popup.is_some() {
            return;
        }
        if !ctx.input(|i| i.focused) {
            return;
        }
        if let Some(text) = read_clipboard() {
            if text != self.last_clipboard {
                self.last_clipboard = text.clone();
                if text != self.last_prompted {
                    if let Some(link) = clipboard::detect_link(&text) {
                        self.last_prompted = link.url.clone();
                        let title = i18n::t(self.lang(), "link_detected_title");
                        self.speak(&format!("{title} - {}", link.platform));
                        self.clip_popup = Some(link);
                        self.clip_popup_focus_pending = true;
                    }
                }
            }
        }
    }

    fn close_popup(&mut self) {
        self.clip_popup = None;
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        if self.setup.is_some() {
            return;
        }
        if self.handle_playlist_keys(ctx) {
            return;
        }
        if self.handle_history_keys(ctx) {
            return;
        }
        if self.handle_update_keys(ctx) {
            return;
        }
        // Info dialog: Esc or Enter closes it.
        if self.info_dialog.is_some() {
            let close = ctx.input(|i| {
                i.key_pressed(egui::Key::Escape)
                    || i.key_pressed(egui::Key::Enter)
                    || i.key_pressed(egui::Key::Space)
            });
            if close {
                ctx.input_mut(|i| {
                    i.events.retain(|e| {
                        !matches!(
                            e,
                            egui::Event::Key {
                                key: egui::Key::Escape
                                    | egui::Key::Enter
                                    | egui::Key::Space,
                                ..
                            }
                        )
                    })
                });
                self.close_info();
            }
            return;
        }

        // Context menu: keyboard navigation (Up/Down/Tab, Enter, Esc/Left).
        if let Some(menu) = self.menu {
            let (esc, left, enter, space, down, up, tab, shift) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::ArrowLeft),
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Space),
                    i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::Tab),
                    i.modifiers.shift,
                )
            });
            let enter = enter || space;
            // Consume handled keys: otherwise egui itself activates the focused
            // button on Enter/Space (and moves focus on Tab/arrows), applying two
            // actions in the same frame.
            if esc || left || enter || down || up || tab {
                ctx.input_mut(|i| {
                    i.events.retain(|e| {
                        !matches!(
                            e,
                            egui::Event::Key {
                                key: egui::Key::Escape
                                    | egui::Key::ArrowLeft
                                    | egui::Key::Enter
                                    | egui::Key::Space
                                    | egui::Key::ArrowDown
                                    | egui::Key::ArrowUp
                                    | egui::Key::Tab,
                                ..
                            }
                        )
                    })
                });
            }
            if esc || left {
                self.apply_menu_action(ctx, MenuAction::Back);
                return;
            }
            if enter {
                if let Some(item) = self.menu_items.get(menu.focus).cloned() {
                    self.apply_menu_action(ctx, item.action);
                }
                return;
            }
            let n = self.menu_items.len();
            if n > 0 && (down || up || tab) {
                // Menus wrap around like Qt QMenu: Down on the last item goes
                // back to the first, Up on the first goes to the last.
                let mut new_focus = menu.focus;
                if down || (tab && !shift) {
                    new_focus = (menu.focus + 1) % n;
                }
                if up || (tab && shift) {
                    new_focus = (menu.focus + n - 1) % n;
                }
                if new_focus != menu.focus {
                    if let Some(m) = &mut self.menu {
                        m.focus = new_focus;
                    }
                    if let Some(id) = self.menu_ids.get(new_focus) {
                        ctx.memory_mut(|m| {
                            m.request_focus(*id);
                            m.move_focus(egui::FocusDirection::None);
                        });
                    }
                }
                if tab {
                    ctx.input_mut(|i| {
                        i.events.retain(|e| {
                            !matches!(
                                e,
                                egui::Event::Key {
                                    key: egui::Key::Tab,
                                    pressed: true,
                                    ..
                                }
                            )
                        })
                    });
                }
                ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
            return;
        }

        if self.clip_popup.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close_popup();
            return;
        }

        // Esc while viewing album tracks restores the previous album list.
        if self.saved_album_results.is_some()
            && self.clip_popup.is_none()
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            ctx.input_mut(|i| consume_keys(i, &[egui::Key::Escape]));
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            if let Some((entries, key)) = self.saved_album_results.take() {
                self.all_results = entries;
                self.apply_results_view();
                let idx = self
                    .results
                    .iter()
                    .position(|e| e.browse_id == key)
                    .unwrap_or(0);
                if self.results.is_empty() {
                    self.clear_selection();
                } else {
                    self.select_only(idx.min(self.results.len() - 1));
                }
                let lang = self.lang().to_string();
                let n = self.results.len();
                let msg = i18n::status_found(&lang, n);
                self.status = msg.clone();
                self.speak(&msg);
                if let Some(cur) = self.selected {
                    self.pending_focus = Some(FocusTarget::Item(cur));
                }
            }
            return;
        }

        // Ctrl+M toggles search mode; Ctrl+Shift+P opens Add to Playlist.
        if self.clip_popup.is_none() {
            let (ctrl_m, ctrl_shift_p) = ctx.input(|i| {
                (
                    i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::M),
                    i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::P),
                )
            });
            if ctrl_m {
                let new_mode = if self.settings.search_mode == "album" {
                    "single"
                } else {
                    "album"
                };
                self.apply_menu_action(ctx, MenuAction::SetMode(new_mode));
                return;
            }
            if ctrl_shift_p {
                self.open_add_to_playlist();
                return;
            }
        }

        // Application key / Shift+F10 on the results list opens the context menu.
        let apps_key =
            ctx.input(|i| i.key_pressed(egui::Key::Menu) || (i.modifiers.shift && i.key_pressed(egui::Key::F10)));
        if apps_key && self.clip_popup.is_none() {
            let focused = ctx.memory(|m| m.focused());
            let on_list = focused
                .map(|f| self.ids.items.contains(&f) || Some(f) == self.ids.empty_list)
                .unwrap_or(false);
            if on_list {
                self.open_menu();
                return;
            }
        }

        // Ctrl+A on the results list selects every row (Qt ExtendedSelection).
        // When the search box has focus, Ctrl+A stays a text-select-all there.
        if self.clip_popup.is_none() && !self.results.is_empty() {
            let ctrl_a = ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A));
            if ctrl_a {
                let focused = ctx.memory(|m| m.focused());
                let on_list = focused
                    .map(|f| self.ids.items.contains(&f))
                    .unwrap_or(false);
                if on_list {
                    ctx.input_mut(|i| consume_keys(i, &[egui::Key::A]));
                    ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                    self.select_all();
                    return;
                }
            }
        }

        let tab_pressed = ctx.input(|i| i.key_pressed(egui::Key::Tab));
        if !tab_pressed {
            return;
        }
        let shift = ctx.input(|i| i.modifiers.shift);
        let focused = ctx.memory(|m| m.focused());
        let Some(focused) = focused else {
            return;
        };
        let mut target: Option<egui::Id> = None;

        if self.clip_popup.is_some() {
            let ids = [
                self.ids.popup_play,
                self.ids.popup_download,
                self.ids.popup_close,
            ];
            if let Some(pos) = ids.iter().position(|x| *x == Some(focused)) {
                let n = ids.len();
                let next = if shift { (pos + n - 1) % n } else { (pos + 1) % n };
                target = ids[next];
            }
        } else if self.ids.items.iter().any(|id| *id == focused) {
            if shift {
                target = self.ids.search_btn;
            } else if self.play_enabled() {
                target = self.ids.play.or(self.ids.download);
            } else {
                target = self.ids.download.or(self.ids.playlists);
            }
        } else if Some(focused) == self.ids.search_btn && shift {
            // Qt: Shift+Tab from the search button returns to the search box.
            target = self.ids.search;
        } else if Some(focused) == self.ids.play && shift {
            // Qt: Shift+Tab from Putar returns to the list at the selected item.
            let idx = self.selected.unwrap_or(0);
            target = self
                .ids
                .items
                .get(idx)
                .copied()
                .or_else(|| self.ids.items.first().copied())
                .or(self.ids.empty_list);
        }

        if let Some(t) = target {
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Key {
                            key: egui::Key::Tab,
                            pressed: true,
                            ..
                        }
                    )
                })
            });
            ctx.memory_mut(|m| {
                m.request_focus(t);
                // Clear the pending Tab direction so egui does not move past our target.
                m.move_focus(egui::FocusDirection::None);
            });
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // eframe resets the global style to the system theme on startup/focus
        // changes; re-apply ours every frame so light-theme contrast tweaks and
        // button padding stick.
        apply_theme(&ctx, &self.settings.theme);
        self.poll_workers();
        self.poll_setup(&ctx);
        if self.setup.is_some() {
            let lang = self.lang().to_string();
            self.draw_setup(ui, &ctx, &lang);
            return;
        }
        self.tick_updater(&ctx);
        self.check_audio_device();
        self.poll_clipboard(&ctx);
        self.handle_keys(&ctx);

        let lang = self.lang().to_string();
        let mut do_search = false;
        let mut do_download = false;
        let mut do_play = false;
        let mut do_album_load: Option<usize> = None;
        let mut do_album_play = false;
        let mut do_add = false;
        let mut do_playlists = false;
        let mut sel_cmd: Option<SelCmd> = None;
        let mut secondary_item: Option<usize> = None;
        let mut list_pending_focus: Option<usize> = None;
        let mut list_interacted = false;

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(2.0);

            let hint_key = if self.settings.search_mode == "album" {
                "hint_album"
            } else {
                "hint_single"
            };
            ui.label(i18n::t(&lang, hint_key));
            ui.horizontal(|ui| {
                let search_id = egui::Id::new("search_input");
                // After the user moved into the results (scroll/click/arrow), the
                // next character typed replaces the previous query instead of
                // being appended to it. One character only: after that the rest
                // of the new query (e.g. "denicaknan wani gelute") is typed on.
                // Cursor/edit keys disarm first, so appending to a query that is
                // still being edited keeps its text.
                if self.search_replace_armed
                    && !self.query.is_empty()
                    && ui.ctx().memory(|m| m.has_focus(search_id))
                {
                    let (typed, moved) = ui.input(|inp| {
                        let mut typed = false;
                        let mut moved = false;
                        for e in &inp.events {
                            match e {
                                egui::Event::Text(t) if !t.is_empty() && t != "\n" && t != "\r" => {
                                    typed = true;
                                }
                                egui::Event::Key { key, pressed: true, .. }
                                    if matches!(
                                        *key,
                                        egui::Key::Backspace
                                            | egui::Key::Delete
                                            | egui::Key::ArrowLeft
                                            | egui::Key::ArrowRight
                                            | egui::Key::Home
                                            | egui::Key::End
                                            | egui::Key::Tab
                                            | egui::Key::Enter
                                            | egui::Key::Escape
                                    ) =>
                                {
                                    moved = true;
                                }
                                _ => {}
                            }
                        }
                        (typed, moved)
                    });
                    if typed {
                        self.query.clear();
                        self.search_replace_armed = false;
                        // Tell the screen reader user that the old query is gone
                        // (the visible box is empty until the typed character lands).
                        let msg = i18n::t(&lang, "previous_text_cleared").to_string();
                        self.say_status(msg);
                    } else if moved {
                        self.search_replace_armed = false;
                    }
                }
                let te = egui::TextEdit::singleline(&mut self.query)
                    .id(search_id)
                    .hint_text(i18n::t(&lang, "placeholder"))
                    .desired_width((ui.available_width() - 150.0).max(120.0));
                let search = ui.add(te);
                ui.ctx().accesskit_node_builder(search.id, |node| {
                    node.set_label(i18n::t(&lang, "search_box_label").to_string());
                });
                self.ids.search = Some(search.id);
                // Must be evaluated BEFORE the sticky-focus fallback below:
                // re-requesting focus in the same frame would clear lost_focus()
                // and swallow the Enter key.
                if search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    do_search = true;
                }
                // Qt always keeps some widget focused. If the window is active and
                // nothing has focus (e.g. startup timing, after a modal closed), fall
                // back to the search box.
                let win_focused = ui.ctx().input(|i| i.focused);
                let no_focus = ui.ctx().memory(|m| m.focused()).is_none();
                if win_focused
                    && no_focus
                    && self.menu.is_none()
                    && self.info_dialog.is_none()
                    && self.clip_popup.is_none()
                {
                    if self.results.is_empty() {
                        search.request_focus();
                    } else if let Some(id) = self
                        .ids
                        .items
                        .get(self.selected.unwrap_or(0))
                        .copied()
                    {
                        ui.ctx().memory_mut(|m| m.request_focus(id));
                    }
                    self.initial_focus_done = true;
                }
                if search.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                    self.pending_focus = Some(FocusTarget::Item(self.selected.unwrap_or(0)));
                    list_interacted = true;
                }
                let btn = ui
                    .push_id("search_btn", |ui| {
                        ui.add(egui::Button::new(i18n::t(&lang, "search_btn")))
                    })
                    .inner;
                self.ids.search_btn = Some(btn.id);
                if btn.clicked() {
                    do_search = true;
                }
            });

            ui.add_space(4.0);
            let list_label = i18n::t(&lang, "results_label");
            let mut item_ids: Vec<egui::Id> = Vec::new();
            if self.results.is_empty() {
                // Qt keeps the (empty) results list as a Tab stop; mirror that so the
                // list is reachable and announced even before a search.
                let resp = ui.add_sized(
                    [ui.available_width(), 22.0],
                    egui::Button::new("").frame(false),
                );
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::List, true, list_label));
                if resp.secondary_clicked() {
                    secondary_item = Some(usize::MAX);
                }
                self.ids.empty_list = Some(resp.id);
                // Sighted empty state: make the large blank area look intentional.
                let rest = (ui.available_height() - 150.0).max(0.0);
                ui.add_space((rest * 0.18).clamp(20.0, 90.0));
                ui.vertical_centered(|ui| {
                    egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::symmetric(18, 12))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(i18n::t(&lang, "empty_results_title"))
                                    .size(15.0)
                                    .strong(),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                egui::RichText::new(i18n::t(&lang, "empty_results_sub")).weak(),
                            );
                        });
                });
            } else {
                self.ids.empty_list = None;
                let scroll_row = self.scroll_to_row.take();
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .accessibility_role(egui::Role::List)
                        .accessibility_label(list_label),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_height((ui.available_height() - 150.0).max(120.0))
                            .show(ui, |ui| {
                                // Scrolling the results means the user is done
                                // with the query: the next typing replaces it.
                                if ui.input(|inp| {
                                    inp.events.iter().any(|e| {
                                        matches!(e, egui::Event::MouseWheel { .. })
                                    })
                                }) {
                                    list_interacted = true;
                                }
                                for i in 0..self.results.len() {
                                    let display = self.results[i].display.clone();
                                    let is_checked = self.checked.contains(&i);
                                    let resp = ui.selectable_label(is_checked, &display);
                                    if scroll_row == Some(i) {
                                        resp.scroll_to_me(Some(egui::Align::Center));
                                    }
                                    if resp.clicked() || resp.secondary_clicked() || resp.double_clicked() {
                                        list_interacted = true;
                                    }
                                    // ListItem WITHOUT toggled state so screen readers say
                                    // "selected/not selected" (like Qt) instead of "checked".
                                    resp.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::Role::ListItem,
                                            true,
                                            display.clone(),
                                        )
                                    });
                                    ui.ctx().accesskit_node_builder(resp.id, |node| {
                                        node.set_selected(is_checked);
                                    });
                                    item_ids.push(resp.id);
                                    if resp.clicked() {
                                        let (ctrl, shift) = ui.input(|inp| {
                                            (
                                                inp.modifiers.command || inp.modifiers.ctrl,
                                                inp.modifiers.shift,
                                            )
                                        });
                                        sel_cmd = Some(if shift {
                                            SelCmd::Extend(i)
                                        } else if ctrl {
                                            SelCmd::Toggle(i)
                                        } else {
                                            SelCmd::Only(i)
                                        });
                                    }
                                    if resp.secondary_clicked() {
                                        secondary_item = Some(i);
                                    }
                                    if resp.double_clicked() {
                                        // Qt: a double click collapses the selection to the
                                        // clicked row, then activates it.
                                        sel_cmd = Some(SelCmd::Only(i));
                                        if self.results[i].is_album {
                                            do_album_load = Some(i);
                                        } else {
                                            do_play = true;
                                        }
                                    }
                                    if resp.has_focus() {
                                        let (down, up, home, end, enter, space, ctrl, shift) =
                                            ui.input(|inp| {
                                                (
                                                    inp.key_pressed(egui::Key::ArrowDown),
                                                    inp.key_pressed(egui::Key::ArrowUp),
                                                    inp.key_pressed(egui::Key::Home),
                                                    inp.key_pressed(egui::Key::End),
                                                    inp.key_pressed(egui::Key::Enter),
                                                    inp.key_pressed(egui::Key::Space),
                                                    inp.modifiers.command
                                                        || inp.modifiers.ctrl,
                                                    inp.modifiers.shift,
                                                )
                                            });
                                        let n = self.results.len();
                                        // No wrap-around: ArrowUp at the top and ArrowDown
                                        // at the bottom stay put (same as v1.7.0).
                                        if (down && i + 1 < n) || (up && i > 0) {
                                            let j = if down { i + 1 } else { i - 1 };
                                            list_pending_focus = Some(j);
                                            sel_cmd = Some(if shift {
                                                SelCmd::Extend(j)
                                            } else if ctrl {
                                                SelCmd::MoveCursor(j)
                                            } else {
                                                SelCmd::Only(j)
                                            });
                                        }
                                        // Home / End jump to the first / last result
                                        // instead of stepping through the whole list.
                                        if (home && i != 0) || (end && i + 1 != n) {
                                            let j = if home { 0 } else { n - 1 };
                                            list_pending_focus = Some(j);
                                            sel_cmd = Some(if shift {
                                                SelCmd::Extend(j)
                                            } else if ctrl {
                                                SelCmd::MoveCursor(j)
                                            } else {
                                                SelCmd::Only(j)
                                            });
                                        }
                                        if down || up || home || end {
                                            list_interacted = true;
                                            ui.ctx().memory_mut(|m| {
                                                m.move_focus(egui::FocusDirection::None)
                                            });
                                        }
                                        if ctrl && space {
                                            sel_cmd = Some(SelCmd::Toggle(i));
                                        } else if space {
                                            sel_cmd = Some(SelCmd::Only(i));
                                        }
                                        if enter {
                                            // Qt itemActivated: album loads its tracks;
                                            // anything else plays the current selection
                                            // (Enter on one of many selected plays them all).
                                            if !self.checked.contains(&i) {
                                                sel_cmd = Some(SelCmd::Only(i));
                                            }
                                            if self.results[i].is_album {
                                                do_album_load = Some(i);
                                            } else {
                                                do_play = true;
                                            }
                                        }
                                    }
                                }
                            });
                    },
                );
            }
            self.ids.items = item_ids;

            ui.add_space(2.0);
            if !self.status.is_empty() {
                ui.label(self.status.clone());
            }
            if let Some((pct, msg)) = &self.progress {
                let pb = ui.add(
                    egui::ProgressBar::new(*pct)
                        .text(msg.clone())
                        .desired_width(f32::INFINITY),
                );
                let progress_name = i18n::t(&lang, "download_progress_label").to_string();
                ui.ctx().accesskit_node_builder(pb.id, |node| {
                    node.set_label(progress_name);
                });
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let sel_now = self.selection();
                let selected_album = sel_now.len() == 1
                    && self
                        .results
                        .get(sel_now[0])
                        .map(|it| it.is_album)
                        .unwrap_or(false);
                let play_text = i18n::t(
                    &lang,
                    if sel_now.len() > 1 {
                        "play_selection"
                    } else if selected_album {
                        "play_album"
                    } else {
                        "play_btn"
                    },
                );
                let play = ui
                    .push_id("play_btn", |ui| {
                        ui.add_enabled(self.play_enabled(), egui::Button::new(play_text))
                    })
                    .inner;
                self.ids.play = Some(play.id);
                if play.clicked() {
                    if selected_album {
                        do_album_play = true;
                    } else {
                        do_play = true;
                    }
                }

                let dl_text = i18n::download_label(
                    &lang,
                    &self.settings.format,
                    &self.settings.quality,
                    self.pitch,
                );
                let dl = ui
                    .push_id("download_btn", |ui| {
                        ui.add(egui::Button::new(dl_text))
                    })
                    .inner;
                self.ids.download = Some(dl.id);
                if dl.clicked() {
                    do_download = true;
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let add_text = i18n::t(&lang, "playlist_add");
                let add = ui
                    .push_id("add_playlist_btn", |ui| {
                        ui.add_enabled(
                            !self.selection().is_empty(),
                            egui::Button::new(add_text),
                        )
                    })
                    .inner;
                self.ids.add = Some(add.id);
                if add.clicked() {
                    do_add = true;
                }
                let my_text = i18n::t(&lang, "playlist_my");
                let pl = ui
                    .push_id("my_playlists_btn", |ui| {
                        ui.add(egui::Button::new(my_text))
                    })
                    .inner;
                self.ids.playlists = Some(pl.id);
                if pl.clicked() {
                    do_playlists = true;
                }
            });
        });

        if list_interacted {
            self.search_replace_armed = true;
        }
        if let Some(cmd) = sel_cmd {
            match cmd {
                SelCmd::Only(i) => self.select_only(i),
                SelCmd::Toggle(i) => self.toggle_checked(i),
                SelCmd::Extend(i) => self.extend_checked(i),
                SelCmd::MoveCursor(i) => {
                    if i < self.results.len() {
                        self.selected = Some(i);
                    }
                }
            }
        }
        if let Some(i) = list_pending_focus {
            if i < self.results.len() {
                self.selected = Some(i);
            }
            self.scroll_to_row = Some(i);
            if let Some(id) = self.ids.items.get(i) {
                ctx.memory_mut(|m| m.request_focus(*id));
            }
        }
        if let Some(target) = self.pending_focus.take() {
            match target {
                FocusTarget::Item(i) => {
                    if let Some(id) = self.ids.items.get(i) {
                        ctx.memory_mut(|m| m.request_focus(*id));
                    }
                }
                FocusTarget::SearchBtn => {
                    if let Some(id) = self.ids.search_btn {
                        ctx.memory_mut(|m| m.request_focus(id));
                    }
                }
                FocusTarget::Search => {
                    if let Some(id) = self.ids.search {
                        ctx.memory_mut(|m| m.request_focus(id));
                    }
                }
                FocusTarget::EmptyList => {
                    if let Some(id) = self.ids.empty_list {
                        ctx.memory_mut(|m| m.request_focus(id));
                    }
                }
            }
        }

        if let Some(i) = secondary_item {
            if i != usize::MAX {
                // Qt select_item_at: right-clicking an unselected row replaces
                // the selection with that row; right-clicking one of several
                // selected rows keeps the multi-selection.
                if !self.checked.contains(&i) {
                    self.select_only(i);
                } else {
                    self.selected = Some(i);
                }
            }
            self.open_menu();
        }
        if do_search {
            self.start_search(&ctx);
        }
        if do_download {
            self.start_download_from_ui(&ctx);
        }
        if let Some(i) = do_album_load {
            self.start_album_load(&ctx, i);
        }
        if do_album_play {
            self.start_album_play(&ctx);
        }
        if do_play {
            self.play_from_main(&ctx);
        }
        if do_add {
            self.open_add_to_playlist();
        }
        if do_playlists {
            self.open_playlist_manager();
        }

        // Clipboard popup (modal)
        if let Some(popup) = self.clip_popup.clone() {
            let mut action: Option<&'static str> = None;
            let modal = egui::Modal::new(egui::Id::new("clip_dialog")).show(&ctx, |ui| {
                ui.set_min_width(440.0);
                ui.heading(format!(
                    "{} - {}",
                    i18n::t(&lang, "link_detected_title"),
                    popup.platform
                ));
                ui.add_space(6.0);
                ui.label(&popup.url);
                ui.add_space(8.0);
                ui.label(i18n::t(&lang, "link_detected_hint"));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let b1 = ui
                        .push_id("dlg_play", |ui| {
                            ui.button(i18n::t(&lang, "link_play"))
                        })
                        .inner;
                    self.ids.popup_play = Some(b1.id);
                    if b1.clicked() {
                        action = Some("play");
                    }
                    let b2 = ui
                        .push_id("dlg_download", |ui| {
                            ui.button(i18n::t(&lang, "link_download"))
                        })
                        .inner;
                    self.ids.popup_download = Some(b2.id);
                    if b2.clicked() {
                        action = Some("download");
                    }
                    let b3 = ui
                        .push_id("dlg_close", |ui| {
                            ui.button(i18n::t(&lang, "link_close"))
                        })
                        .inner;
                    self.ids.popup_close = Some(b3.id);
                    if b3.clicked() {
                        action = Some("close");
                    }
                    if self.clip_popup_focus_pending {
                        b1.request_focus();
                        self.clip_popup_focus_pending = false;
                    }
                });
            });
            let _ = modal;

            match action {
                Some("play") => {
                    let url = popup.url.clone();
                    self.close_popup();
                    self.history.add(history::Entry {
                        kind: "song".to_string(),
                        title: url.clone(),
                        url: url.clone(),
                        channel: String::new(),
                        duration: None,
                        played_at: history::now_unix(),
                    });
                    self.play_urls(vec![url], true, None);
                }
                Some("download") => {
                    let url = popup.url.clone();
                    self.close_popup();
                    self.start_download(&ctx, url.clone(), url, false, None, None);
                }
                Some("close") => {
                    self.close_popup();
                }
                _ => {}
            }
        }

        // Context menu modal
        if self.menu.is_some() {
            let menu_level = self.menu.map(|m| m.level).unwrap_or(MenuLevel::Main);
            let (title, items) = self.build_menu(&lang);
            self.menu_items = items;
            let items_for_draw = self.menu_items.clone();
            let mut chosen: Option<MenuAction> = None;
            let mut ids: Vec<egui::Id> = Vec::new();
            let _ = egui::Modal::new(egui::Id::new("ctx_menu")).show(&ctx, |ui| {
                ui.set_min_width(320.0);
                ui.heading(&title);
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .max_height(520.0)
                    .show(ui, |ui| {
                        for (idx, item) in items_for_draw.iter().enumerate() {
                            let mut label = item.label.clone();
                            if item.checked {
                                label.push_str(&format!(
                                    " ({})",
                                    i18n::t(&lang, "selected_suffix")
                                ));
                            }
                            let b = ui
                                .push_id(("menu_item", menu_level as u8 as usize, idx), |ui| {
                                    ui.add(
                                        egui::Button::new(label).min_size(egui::vec2(300.0, 0.0)),
                                    )
                                })
                                .inner;
                            ids.push(b.id);
                            if b.clicked() {
                                chosen = Some(item.action.clone());
                            }
                        }
                    });
            });
            self.menu_ids = ids;
            let focus = self.menu.map(|m| m.focus).unwrap_or(0);
            if self.menu_focus_pending {
                if let Some(id) = self
                    .menu_ids
                    .get(focus.min(self.menu_ids.len().saturating_sub(1)))
                {
                    ctx.memory_mut(|m| m.request_focus(*id));
                }
                self.menu_focus_pending = false;
            }
            if let Some(action) = chosen {
                self.apply_menu_action(&ctx, action);
            }
        }

        self.draw_playlist_dialogs(&ctx, &lang);
        self.draw_history_dialog(&ctx, &lang);
        self.draw_update_dialog(&ctx, &lang);

        // Info dialog modal (Help / About / Donate / Update)
        if let Some(dlg) = self.info_dialog.clone() {
            let mut close = false;
            let _ = egui::Modal::new(egui::Id::new("info_dialog")).show(&ctx, |ui| {
                ui.set_min_width(560.0);
                ui.heading(&dlg.title);
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .show(ui, |ui| {
                        ui.label(&dlg.body);
                    });
                ui.add_space(8.0);
                let ok_label = dlg
                    .ok_label
                    .clone()
                    .unwrap_or_else(|| i18n::t(&lang, "link_close").to_string());
                let ok = ui
                    .push_id("info_ok", |ui| ui.button(ok_label))
                    .inner;
                self.info_ok_id = Some(ok.id);
                if ok.clicked() {
                    close = true;
                }
                if self.info_focus_pending {
                    ok.request_focus();
                    self.info_focus_pending = false;
                }
            });
            if close {
                self.close_info();
            }
        }

        ctx.request_repaint_after(Duration::from_millis(200));
    }
}

/// Window and taskbar icon, decoded from the PNG embedded at build time
/// (the same art as the exe's .ico resource, made in design/icon).
fn app_icon() -> Option<egui::IconData> {
    let bytes: &[u8] = include_bytes!("../assets/icon-256.png");
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let data = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(data.len() / 3 * 4);
            for px in data.chunks_exact(3) {
                out.extend_from_slice(px);
                out.push(255);
            }
            out
        }
        _ => return None,
    };
    Some(egui::IconData { rgba, width: info.width, height: info.height })
}

/// Release builds rename themselves to identity::APP_EXE_NAME on first run
/// (e.g. an existing v1.7.0 install is still VidDownloader.exe): copy self to
/// the new name, start that copy, and let this process exit. The new process
/// gets VID_ACCESS_RENAME_OLD and removes the old file after a short delay.
fn maybe_self_rename() -> bool {
    if cfg!(debug_assertions) {
        return false;
    }
    if let Ok(old) = std::env::var("VID_ACCESS_RENAME_OLD") {
        let old_path = PathBuf::from(old);
        std::thread::spawn(move || {
            for _ in 0..40 {
                std::thread::sleep(Duration::from_millis(250));
                if !old_path.exists() {
                    break;
                }
                if std::fs::remove_file(&old_path).is_ok() {
                    break;
                }
            }
        });
    }
    let Ok(cur) = std::env::current_exe() else {
        return false;
    };
    let name = cur
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if name.eq_ignore_ascii_case(identity::APP_EXE_NAME) {
        return false;
    }
    let Some(dir) = cur.parent() else {
        return false;
    };
    let target = dir.join(identity::APP_EXE_NAME);
    if target == cur {
        return false;
    }
    if std::fs::copy(&cur, &target).is_err() {
        return false;
    }
    let spawned = std::process::Command::new(&target)
        .env("VID_ACCESS_RENAME_OLD", cur.as_os_str())
        .spawn()
        .is_ok();
    spawned
}

fn main() -> eframe::Result {
    if maybe_self_rename() {
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([980.0, 700.0])
        .with_min_inner_size([780.0, 560.0])
        .with_title(identity::APP_DISPLAY_NAME);
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        identity::APP_DISPLAY_NAME,
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
