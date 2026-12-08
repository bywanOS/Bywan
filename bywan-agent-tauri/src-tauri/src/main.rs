#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Bywan Agent v4 Tauri: satu jendela, child webview per agent dengan
// folder data WebView2 sendiri, tombol melayang + popup overlay di atas
// halaman (halaman tidak bergeser/tidak hitam). Pengganti Electron
// 112 MB: WebView2 bawaan Windows yang dipakai, installer belasan MB.
//
// Batas yang dipertahankan: tidak mengetik otomatis, tidak scraping isi
// percakapan, tidak impor cookie, tidak auto-approve, tidak mengambil
// token. Halaman agent remote tidak diberi akses API Tauri; satu-satunya
// script suntikan adalah pendengar notifikasi + shortcut + deteksi
// avatar agent dari halamannya sendiri (init.js). Avatar otomatis
// hanya gambar avatar/profil/og:image/favicon halaman agent itu,
// dikecilkan di halaman; cookie/token sesi tidak pernah dikirim ke app.
// Login email/kode per tab; tombol Google ditolak browser tertanam.

mod logic;

use logic::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::webview::{
    DownloadEvent, NewWindowFeatures, NewWindowResponse, PageLoadEvent, WebviewBuilder,
};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize,
    WebviewUrl, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

const INIT_SCRIPT: &str = include_str!("init.js");
const LINK_PREFIX: &str = "__BYWAN_LINK__";
const MANIFEST_URL: &str = UPDATE_MANIFEST_URL;
/// Mode bukti CI (RP-39): buka pop-out daftar agent sesudah start
/// supaya screenshot menangkap pop-out-nya, bukan UI utama. Hanya
/// membuka overlay yang sama seperti klik tombol melayang; tidak
/// mengubah state/sesi dan tidak memberi akses tambahan apa pun.
const SCREENSHOT_POPOUT_ARG: &str = "--screenshot-popout";
const SCREENSHOT_POPOUT_ENV: &str = "BYWAN_SCREENSHOT_POPOUT";
const SCREENSHOT_POPOUT_TITLE: &str = "Bywan Agent Popout Screenshot";

fn screenshot_popout_requested() -> bool {
    std::env::var_os(SCREENSHOT_POPOUT_ENV).is_some_and(|value| value == "1")
        || std::env::args().any(|arg| arg == SCREENSHOT_POPOUT_ARG)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Persisted {
    bounds: Option<Bounds>,
    maximized: bool,
    active_id: String,
    zoom: HashMap<String, f64>,
    button_pos: Option<(i32, i32)>,
    notifications: bool,
    /// Hemat memori: tutup mesin agent tidak aktif >5 menit.
    #[serde(default = "default_true")]
    memory_saver: bool,
    /// Buka link keluar (host lain, bukan login) di browser
    /// eksternal bawaan sistem (Chrome). Default mati.
    #[serde(default)]
    open_links_external: bool,
    unread: Vec<String>,
    theme: usize,
    theme_style: usize,
    custom_accounts: Vec<CustomRecord>,
    /// Id agent bawaan di roster. None = state lama (sebelum v4.1.0)
    /// atau belum dimigrasi; load_persisted yang memutuskan: file ada
    /// -> roster lama persis, file tidak ada -> Muse+Crosswalk saja.
    #[serde(default)]
    builtin_ids: Option<Vec<String>>,
    /// True hanya untuk pengguna lama hasil migrasi (varian Crosswalk
    /// dan roster lamanya dipertahankan).
    #[serde(default)]
    legacy_roster: bool,
    /// Nama tampil hasil rename agent bawaan, per id. Id/profil/URL
    /// tidak berubah, jadi sesi aman.
    #[serde(default)]
    account_names: HashMap<String, String>,
    /// Keterangan opsional per id agent; kosong = tidak tampil.
    #[serde(default)]
    account_notes: HashMap<String, String>,
    /// Avatar custom per id agent: data URL gambar kecil (maks 256px,
    /// dikecilkan UI) hasil unggahan di form edit. State lama tanpa
    /// field ini tetap terbaca (default kosong = ikon merek); rename
    /// tidak menyentuhnya karena kuncinya id, bukan nama.
    #[serde(default)]
    account_avatars: HashMap<String, String>,
    /// Avatar otomatis per id agent, hasil deteksi init.js dari
    /// halaman agent itu sendiri. Terpisah dari avatar manual di atas:
    /// manual selalu menang, hapus manual kembali ke otomatis ini.
    /// URL sumber tidak disimpan (bisa berisi token CDN), hanya
    /// data URL gambar kecil + hash dedupe + asal deteksi.
    #[serde(default)]
    account_auto_avatars: HashMap<String, AutoAvatarRecord>,
    /// Epoch deteksi avatar otomatis. State sebelum v4.7.0 (epoch 0)
    /// bisa menyimpan ikon generik salah deteksi (mis. jam); sekali
    /// dibersihkan saat load, deteksi ketat mengisi ulang yang benar.
    #[serde(default)]
    auto_avatar_epoch: u32,
    /// Bywan Talk: Project URL Supabase (prefill URL Mr Wan, bisa
    /// diganti proyek sendiri) + anon/publishable key. Key hanya di
    /// state file lokal ini; ke shell hanya bentuk ter-mask, ke
    /// halaman Talk hanya fragment sekali pakai. State lama tanpa
    /// field ini: URL prefill, key kosong (diisi di Pengaturan).
    #[serde(default = "default_talk_url")]
    talk_url: String,
    #[serde(default)]
    talk_anon_key: String,
    /// Bahasa UI app + Talk: "id" (default) atau "en".
    #[serde(default = "default_language")]
    language: String,
}
fn default_language() -> String { "id".to_string() }

fn default_talk_url() -> String {
    DEFAULT_TALK_SUPABASE_URL.to_string()
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl Default for Persisted {
    fn default() -> Self {
        Self {
            bounds: None,
            maximized: false,
            active_id: "muse".into(),
            zoom: HashMap::new(),
            button_pos: None,
            notifications: true,
            memory_saver: true,
            open_links_external: false,
            unread: Vec::new(),
            theme: 0,
            theme_style: 0,
            custom_accounts: Vec::new(),
            builtin_ids: None,
            legacy_roster: false,
            account_names: HashMap::new(),
            account_notes: HashMap::new(),
            account_avatars: HashMap::new(),
            account_auto_avatars: HashMap::new(),
            auto_avatar_epoch: 0,
            talk_url: default_talk_url(),
            talk_anon_key: String::new(),
            language: default_language(),
        }
    }
}

#[derive(Clone)]
struct DownloadRecord {
    account_id: String,
    filename: String,
    path: PathBuf,
    state: String,
}

/// Pembungkus environment WebView2 supaya bisa disimpan di `AppState`
/// (yang wajib `Send + Sync` untuk state Tauri), padahal antarmuka COM
/// `ICoreWebView2Environment` sendiri tidak `Send`.
#[cfg(windows)]
#[derive(Clone)]
struct SendEnv(webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment);

// SAFETY: nilai ini hanya pernah disentuh di thread utama/UI.
// - Satu-satunya tempat memasukkan: closure `with_webview`, yang oleh
//   Tauri dijalankan di thread utama.
// - Satu-satunya tempat membaca/mengkloning: handler `on_new_window`,
//   yang dipanggil WebView2 dari event `NewWindowRequested` di thread
//   UI yang sama; hasil kloning langsung diserahkan ke
//   `with_environment` dan dibuang di thread itu juga.
// - Nilai lama yang tergantikan dibuang di closure `with_webview`
//   (thread utama), dan sisa map dibuang saat aplikasi berhenti di
//   thread utama. Tidak ada jalur yang memakai, mengkloning, atau
//   membuang environment ini dari thread lain; `Mutex` di `AppState`
//   hanya menjaga map-nya, bukan memindahkan pemakaian COM-nya.
#[cfg(windows)]
unsafe impl Send for SendEnv {}
#[cfg(windows)]
unsafe impl Sync for SendEnv {}

struct Inner {
    persisted: Persisted,
    overlay_kind: Option<String>,
    last_blur_close: Option<(String, Instant)>,
    popout_account: Option<String>,
    popout_until: Option<Instant>,
    last_signal: HashMap<String, Instant>,
    last_system_account: Option<String>,
    downloads: HashMap<String, DownloadRecord>,
    /// Unduhan yang pop-out-nya ditutup pengguna: jangan tampilkan
    /// lagi (progres/selesai/gagal) untuk id ini selama proses hidup.
    dismissed_downloads: HashSet<String>,
    download_seq: u64,
    popup_seq: u64,
    main_thread_id: Option<std::thread::ThreadId>,
    last_bounds_save: Option<Instant>,
    history: HashMap<String, (Vec<String>, usize)>,
    loading: HashMap<String, bool>,
    /// Perakit chunk data URL avatar otomatis per agent + waktunya.
    avatar_chunks: HashMap<String, (AvatarChunkAssembler, Instant)>,
    /// Percobaan fetch avatar URL terakhir per agent (hash, waktu):
    /// dedupe + throttle supaya halaman tidak menyuruh fetch beruntun.
    avatar_fetch_at: HashMap<String, (String, Instant)>,
    /// Terakhir agent dibuka/ditinggalkan, untuk hemat memori.
    last_used: HashMap<String, Instant>,
    minimized_since: Option<Instant>,
    /// Luminansi latar halaman per agent (0..1000) untuk tint
    /// hitam/putih ikon tombol melayang.
    page_bg_lum: HashMap<String, u32>,
    /// Environment WebView2 per agent, supaya popup login memakai
    /// environment yang sama dengan webview pembukanya (syarat Windows).
    #[cfg(windows)]
    environments: HashMap<String, SendEnv>,
}

fn default_true() -> bool {
    true
}

struct AppState(Mutex<Inner>);

fn lock(state: &AppState) -> std::sync::MutexGuard<'_, Inner> {
    state.0.lock().unwrap_or_else(|e| e.into_inner())
}

fn accounts(inner: &Inner) -> Vec<Account> {
    merge_accounts(
        inner.persisted.builtin_ids.as_deref().unwrap_or(&[]),
        inner.persisted.legacy_roster,
        &inner.persisted.account_names,
        &inner.persisted.account_notes,
        &inner.persisted.custom_accounts,
    )
}

fn find_account(inner: &Inner, id: &str) -> Option<Account> {
    accounts(inner).into_iter().find(|a| a.id == id)
}

fn data_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn profiles_dir(app: &AppHandle) -> PathBuf {
    data_dir(app).join("profiles")
}

fn state_file(app: &AppHandle) -> PathBuf {
    data_dir(app).join("state.json")
}

fn load_persisted(app: &AppHandle) -> Persisted {
    // Migrasi roster v4.1.0: state file SUDAH ADA (pengguna lama)
    // tanpa builtin_ids -> roster lama persis (Grup/Wanna/ALLFAA/
    // Claude/ChatGPT/Crosswalk/Gemini/WhatsApp + custom), sesi/nama
    // tidak disentuh. State file TIDAK ADA (instalasi baru) -> hanya
    // satu Muse + Crosswalk generik. Keputusan ini sekali: hasilnya
    // tersimpan di builtin_ids/legacy_roster pada save berikutnya.
    let state_path = state_file(app);
    let state_existed = state_path.exists();
    let mut persisted: Persisted = std::fs::read_to_string(&state_path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    if persisted.builtin_ids.is_none() {
        if state_existed {
            persisted.legacy_roster = true;
            persisted.builtin_ids = Some(legacy_builtin_ids());
        } else {
            persisted.legacy_roster = false;
            persisted.builtin_ids = Some(fresh_builtin_ids());
        }
    }
    persisted.builtin_ids = Some(sanitize_builtin_ids(
        persisted.builtin_ids.as_deref().unwrap_or(&[]),
        persisted.legacy_roster,
    ));
    persisted.account_names = sanitize_account_names(
        &persisted.account_names,
        persisted.builtin_ids.as_deref().unwrap_or(&[]),
    );
    persisted.custom_accounts = sanitize_custom_accounts(&persisted.custom_accounts);
    persisted.theme = sanitize_theme_index(persisted.theme as i64);
    persisted.theme_style = sanitize_theme_style(persisted.theme_style as i64);
    let roster = merge_accounts(
        persisted.builtin_ids.as_deref().unwrap_or(&[]),
        persisted.legacy_roster,
        &persisted.account_names,
        &persisted.account_notes,
        &persisted.custom_accounts,
    );
    if !roster.iter().any(|a| a.id == persisted.active_id) {
        persisted.active_id = roster
            .first()
            .map(|a| a.id.clone())
            .unwrap_or_else(|| "muse".into());
    }
    let valid: Vec<String> = roster.iter().map(|a| a.id.clone()).collect();
    persisted.account_notes = sanitize_account_notes(&persisted.account_notes, &valid);
    persisted.account_avatars = sanitize_account_avatars(&persisted.account_avatars, &valid);
    if persisted.auto_avatar_epoch < 1 {
        // Sekali: buang hasil deteksi lama yang bisa salah ambil
        // ikon generik; deteksi ketat v4.7.0 mengisi ulang.
        persisted.account_auto_avatars.clear();
        persisted.auto_avatar_epoch = 1;
    }
    persisted.account_auto_avatars = sanitize_auto_avatars(&persisted.account_auto_avatars, &roster);
    persisted.unread = sanitize_unread(&persisted.unread, &valid);
    // Config Talk tersimpan dibersihkan: URL tidak valid kembali ke
    // prefill, key kotor (spasi/secret) dibuang, tidak pernah dipakai.
    persisted.talk_url = persisted.talk_url.trim().trim_end_matches('/').to_string();
    if persisted.talk_url.is_empty() {
        persisted.talk_url = default_talk_url();
    }
    persisted.talk_anon_key = persisted.talk_anon_key.trim().to_string();
    if !persisted.talk_anon_key.is_empty()
        && validate_talk_config(&persisted.talk_url, &persisted.talk_anon_key).is_err()
    {
        if validate_talk_config(DEFAULT_TALK_SUPABASE_URL, &persisted.talk_anon_key).is_ok() {
            persisted.talk_url = default_talk_url();
        } else {
            persisted.talk_anon_key = String::new();
        }
    }
    persisted
}

fn save_persisted(app: &AppHandle, inner: &Inner) {
    save_persisted_data(app, &inner.persisted);
}

fn save_persisted_data(app: &AppHandle, persisted: &Persisted) {
    let dir = data_dir(app);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string_pretty(persisted) {
        let _ = std::fs::write(state_file(app), text);
    }
}

fn system_dark(app: &AppHandle) -> bool {
    app.get_window("main")
        .and_then(|w| w.theme().ok())
        .map(|t| t == tauri::Theme::Dark)
        .unwrap_or(true)
}

fn theme_colors(app: &AppHandle, inner: &Inner) -> Theme {
    resolve_theme(inner.persisted.theme, system_dark(app))
}

fn public_state(
    app: &AppHandle,
    inner: &Inner,
    dark: bool,
    created: &std::collections::HashSet<String>,
) -> serde_json::Value {
    let roster = accounts(inner);
    let (can_back, can_forward) = inner
        .history
        .get(&inner.persisted.active_id)
        .map(|(stack, index)| (*index > 0, *index + 1 < stack.len()))
        .unwrap_or((false, false));
    serde_json::json!({
        "version": VERSION,
        "sessionsDir": profiles_dir(app).to_string_lossy(),
        "manifestUrl": MANIFEST_URL,
        "activeId": inner.persisted.active_id,
        "canGoBack": can_back,
        "canGoForward": can_forward,
        "loading": inner.loading.get(&inner.persisted.active_id).copied().unwrap_or(false),
        "overlayKind": inner.overlay_kind,
        "notificationsEnabled": inner.persisted.notifications,
        "memorySaverEnabled": inner.persisted.memory_saver,
        "openLinksExternal": inner.persisted.open_links_external,
        "language": if inner.persisted.language == "en" { "en" } else { "id" },
        "theme": inner.persisted.theme,
        "themeStyle": inner.persisted.theme_style,
        "themeStyles": THEME_STYLES,
        "themeColors": resolve_theme(inner.persisted.theme, dark),
        "themes": THEMES.iter().enumerate().map(|(i, t)| serde_json::json!({
            "name": t.name,
            "swatch": resolve_theme(i, dark),
        })).collect::<Vec<_>>(),
        // Talk: URL + key ter-mask saja; key mentah tidak pernah
        // dikirim ke shell (Pengaturan menampilkan mask-nya).
        "talk": {
            "url": inner.persisted.talk_url,
            "anonKeyMasked": mask_talk_key(&inner.persisted.talk_anon_key),
            "configured": validate_talk_config(
                &inner.persisted.talk_url, &inner.persisted.talk_anon_key).is_ok(),
        },
        "unread": inner.persisted.unread,
        "hasUnread": !inner.persisted.unread.is_empty(),
        "pageBgLum": inner.page_bg_lum.get(&inner.persisted.active_id).copied(),
        "presets": presets(),
        "shortcutHint": shortcut_hint(roster.len()),
        "accounts": roster.iter().map(|a| serde_json::json!({
            "id": a.id, "name": a.name, "role": a.role,
            "shortRole": a.short_role, "url": a.url,
            "service": a.service, "custom": a.custom,
            // avatar = yang tampil (manual menang atas otomatis);
            // manualAvatar/autoAvatar untuk form edit.
            "avatar": effective_avatar(
                inner.persisted.account_avatars.get(&a.id),
                inner.persisted.account_auto_avatars.get(&a.id),
                auto_avatar_allowed(a),
            ),
            "manualAvatar": inner.persisted.account_avatars.get(&a.id),
            "autoAvatar": if auto_avatar_allowed(a) {
                inner
                    .persisted
                    .account_auto_avatars
                    .get(&a.id)
                    .map(|r| &r.data_url)
            } else {
                None
            },
            "created": created.contains(&a.id),
            "unread": inner.persisted.unread.contains(&a.id),
        })).collect::<Vec<_>>(),
    })
}

fn push_state(app: &AppHandle) {
    // Panggilan window/webview di luar lock: handler event window bisa
    // butuh lock yang sama, memegangnya di sini = deadlock UI.
    let dark = system_dark(app);
    let roster_ids: Vec<String> = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        accounts(&inner).iter().map(|a| a.id.clone()).collect()
    };
    let created: std::collections::HashSet<String> = roster_ids
        .into_iter()
        .filter(|id| app.get_webview(&agent_label(id)).is_some())
        .collect();
    let payload = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        public_state(app, &inner, dark, &created)
    };
    // Hanya jendela shell lokal, bukan webview agent remote.
    for label in ["button", "overlay", "popout"] {
        let _ = app.emit_to(label, "state", payload.clone());
    }
}

fn agent_label(id: &str) -> String {
    format!("agent-{id}")
}

fn main_content_rect(app: &AppHandle) -> Option<Rect> {
    let window = app.get_window("main")?;
    let pos = window.inner_position().ok()?;
    let size = window.inner_size().ok()?;
    let scale = window.scale_factor().unwrap_or(1.0);
    Some(Rect {
        x: (pos.x as f64 / scale) as i32,
        y: (pos.y as f64 / scale) as i32,
        width: (size.width as f64 / scale) as i32,
        height: (size.height as f64 / scale) as i32,
    })
}

fn position_button(app: &AppHandle) {
    let Some(content) = main_content_rect(app) else {
        return;
    };
    let pos = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        clamp_button_pos(inner.persisted.button_pos, content.width, content.height)
    };
    if let Some(button) = app.get_webview_window("button") {
        let _ = button.set_position(LogicalPosition::new(
            (content.x + pos.0) as f64,
            (content.y + pos.1) as f64,
        ));
    }
}

fn position_overlay(app: &AppHandle) {
    let Some(content) = main_content_rect(app) else {
        return;
    };
    let (kind, anchor) = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        (
            inner
                .overlay_kind
                .clone()
                .unwrap_or_else(|| "agents".into()),
            clamp_button_pos(inner.persisted.button_pos, content.width, content.height),
        )
    };
    let bounds = overlay_bounds(content, &kind, anchor);
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.set_position(LogicalPosition::new(bounds.x as f64, bounds.y as f64));
        let _ = overlay.set_size(LogicalSize::new(bounds.width as f64, bounds.height as f64));
    }
}

fn position_popout(app: &AppHandle) {
    let Some(content) = main_content_rect(app) else {
        return;
    };
    let anchor = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        clamp_button_pos(inner.persisted.button_pos, content.width, content.height)
    };
    let bounds = popout_bounds(content, anchor);
    if let Some(popout) = app.get_webview_window("popout") {
        let _ = popout.set_position(LogicalPosition::new(bounds.x as f64, bounds.y as f64));
        let _ = popout.set_size(LogicalSize::new(bounds.width as f64, bounds.height as f64));
    }
}

fn app_focused(app: &AppHandle) -> bool {
    ["main", "button", "overlay", "popout"].iter().any(|label| {
        app.get_window(label)
            .and_then(|w| w.is_focused().ok())
            .unwrap_or(false)
            || app
                .get_webview_window(label)
                .and_then(|w| w.is_focused().ok())
                .unwrap_or(false)
    })
}

fn main_minimized(app: &AppHandle) -> bool {
    app.get_window("main")
        .and_then(|w| w.is_minimized().ok())
        .unwrap_or(true)
}

fn hide_popout(app: &AppHandle) {
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.popout_account = None;
        inner.popout_until = None;
    }
    if let Some(popout) = app.get_webview_window("popout") {
        let _ = popout.hide();
    }
}

fn show_popout(
    app: &AppHandle,
    account: &Account,
    title: &str,
    body: &str,
    download: Option<(&str, &str)>,
    sticky: bool,
) {
    if main_minimized(app) {
        return;
    }
    // Pop-out unduhan yang sudah ditutup pengguna tidak boleh
    // muncul lagi dari polling progres/selesai.
    if let Some((id, _)) = download {
        let state = app.state::<AppState>();
        if lock(&state).dismissed_downloads.contains(id) {
            return;
        }
    }
    position_popout(app);
    let avatar = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        effective_avatar(
            inner.persisted.account_avatars.get(&account.id),
            inner.persisted.account_auto_avatars.get(&account.id),
            auto_avatar_allowed(account),
        )
    };
    let payload = serde_json::json!({
        "id": account.id,
        "agentName": account.name,
        "avatar": avatar,
        "title": title,
        "body": body,
        "downloadId": download.map(|d| d.0),
        "downloadState": download.map(|d| d.1),
    });
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.popout_account = Some(account.id.clone());
        // Tidak ada pop-out abadi: progres unduhan pun tenggat
        // 20 detik (polling memperbaruinya hanya selagi ukuran
        // file benar-benar bertambah), selesai/gagal 8 detik,
        // notifikasi biasa 4 detik. Dulu sticky = None membuat
        // kartu "Mengunduh ..." nyangkut selamanya kalau event
        // Finished tidak pernah cocok/terkirim.
        inner.popout_until = Some(
            Instant::now()
                + Duration::from_secs(if sticky {
                    20
                } else if download.is_some() {
                    8
                } else {
                    4
                }),
        );
    }
    let _ = app.emit_to("popout", "popout", payload);
    if let Some(popout) = app.get_webview_window("popout") {
        let _ = popout.show();
    }
    // Penjaga waktu sembunyi: thread ringan memeriksa tenggat terakhir.
    let handle = app.clone();
    let download_owned: Option<(String, String)> =
        download.map(|(id, state)| (id.to_string(), state.to_string()));
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(if download_owned.is_some() {
            20
        } else {
            4
        }));
        let due = {
            let state = handle.state::<AppState>();
            let inner = lock(&state);
            inner
                .popout_until
                .map(|until| Instant::now() >= until)
                .unwrap_or(false)
        };
        if due {
            hide_popout(&handle);
        }
    });
}

fn show_system_notification(app: &AppHandle, account: &Account, title: &str, body: &str) {
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.last_system_account = Some(account.id.clone());
    }
    let heading = if title != account.name && !title.is_empty() {
        format!("{}: {}", account.name, title)
    } else {
        account.name.clone()
    };
    let text = if body.is_empty() {
        "Ada notifikasi baru. Klik untuk membuka."
    } else {
        body
    };
    let _ = app
        .notification()
        .builder()
        .title(heading)
        .body(text)
        .show();
}

fn handle_signal(app: &AppHandle, account_id: &str, signal: Signal) {
    if let Signal::PageBg { lum_milli } = signal {
        let changed = {
            let state = app.state::<AppState>();
            let mut inner = lock(&state);
            let old = inner.page_bg_lum.insert(account_id.to_string(), lum_milli);
            old.map_or(true, |o| o.abs_diff(lum_milli) > 60)
                && inner.persisted.active_id == account_id
        };
        if changed {
            push_state(app);
        }
        return;
    }
    let focused = app_focused(app);
    let minimized = main_minimized(app);
    let (account, decision, title, body) = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        let Some(account) = find_account(&inner, account_id) else {
            return;
        };
        if signal == Signal::BadgeClear {
            inner.persisted.unread.retain(|id| id != account_id);
            save_persisted(app, &inner);
            drop(inner);
            push_state(app);
            return;
        }
        let decision = decide_notification(
            inner.persisted.notifications,
            account_id,
            &inner.persisted.active_id.clone(),
            focused,
            minimized,
        );
        if !decision.mark {
            return;
        }
        // Sinyal sama beruntun cukup sekali dalam 6 detik per agent.
        let kind = match &signal {
            Signal::Notification { title, .. } => format!("notification|{title}"),
            Signal::Badge { .. } => "badge".into(),
            Signal::Live => "live".into(),
            Signal::BadgeClear | Signal::PageBg { .. } => unreachable!(),
        };
        let key = format!("{account_id}|{kind}");
        let now = Instant::now();
        let recent_for_account = inner.last_signal.iter().any(|(k, at)| {
            k.starts_with(&format!("{account_id}|"))
                && now.duration_since(*at) < Duration::from_secs(6)
        });
        if inner
            .last_signal
            .get(&key)
            .is_some_and(|at| now.duration_since(*at) < Duration::from_secs(6))
        {
            return;
        }
        inner.last_signal.insert(key, now);
        if !inner.persisted.unread.contains(&account_id.to_string()) {
            inner.persisted.unread.push(account_id.to_string());
        }
        save_persisted(app, &inner);
        let (title, body) = match &signal {
            Signal::Notification { title, body } if !title.is_empty() => {
                (title.clone(), body.clone())
            }
            Signal::Notification { body, .. } => ("Ada notifikasi baru".into(), body.clone()),
            _ => ("Ada notifikasi baru".into(), String::new()),
        };
        if recent_for_account {
            drop(inner);
            push_state(app);
            return;
        }
        (account, decision, title, body)
    };
    push_state(app);
    if decision.popout {
        show_popout(app, &account, &title, &body, None, false);
    }
    if decision.system {
        show_system_notification(app, &account, &title, &body);
    }
}

fn handle_shortcut(app: &AppHandle, key: &str, step: Option<f64>) {
    match key {
        "," => {
            let _ = toggle_overlay_inner(app, "settings");
        }
        "=" | "+" => zoom_active(app, 0.1, false),
        "-" => zoom_active(app, -0.1, false),
        "0" | "zoom-reset" => zoom_active(app, 0.0, true),
        // Ctrl+wheel/pinch/toolbar dari init.js: langkah float
        // (arah + besar), dibatasi di sini juga supaya sinyal rusak
        // tidak melompatkan zoom. zoom-sync = langkah 0, hanya minta
        // persen otoritatif untuk toolbar PDF.
        "zoom" => {
            if let Some(step) = step.filter(|v| v.is_finite()) {
                zoom_active(app, step.clamp(-1.0, 1.0), false);
            }
        }
        "zoom-sync" => zoom_active(app, 0.0, false),
        digit => {
            if let Ok(n) = digit.parse::<usize>() {
                let id = {
                    let state = app.state::<AppState>();
                    let inner = lock(&state);
                    accounts(&inner)
                        .get(n.wrapping_sub(1))
                        .filter(|_| n >= 1 && n <= 9)
                        .map(|a| a.id.clone())
                };
                if let Some(id) = id {
                    let _ = switch_account_inner(app, &id);
                }
            }
        }
    }
}

// --- Avatar otomatis ----------------------------------------------------

/// Simpan avatar otomatis kalau berubah; manual tidak disentuh (manual
/// tetap menang di tampilan). `expected_fetch_hash` untuk jalur fetch:
/// hasil fetch lama yang selesai belakangan tidak menimpa yang baru.
fn store_auto_avatar(
    app: &AppHandle,
    account_id: &str,
    record: AutoAvatarRecord,
    expected_fetch_hash: Option<&str>,
) {
    let changed = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        match find_account(&inner, account_id) {
            Some(account) if auto_avatar_allowed(&account) => {}
            _ => return,
        }
        if let Some(hash) = expected_fetch_hash {
            let current = inner
                .avatar_fetch_at
                .get(account_id)
                .map(|(h, _)| h.as_str());
            if current != Some(hash) {
                return;
            }
        }
        let same = inner
            .persisted
            .account_auto_avatars
            .get(account_id)
            .is_some_and(|old| old.hash == record.hash && old.data_url == record.data_url);
        if same {
            false
        } else {
            inner
                .persisted
                .account_auto_avatars
                .insert(account_id.to_string(), record);
            save_persisted(app, &inner);
            true
        }
    };
    if changed {
        push_state(app);
    }
}

/// Ambil gambar avatar dari URL fallback TANPA cookie/header sesi apa
/// pun. Setiap lompatan redirect divalidasi ulang (https publik, port
/// standar, bukan alamat privat — pagar SSRF di logic.rs), tipe dan
/// ukuran dicek seperti avatar manual. URL-nya sendiri tidak disimpan.
fn fetch_auto_avatar(url: &str, account_url: &str) -> Option<String> {
    let local_http =
        account_url.starts_with("http://localhost") || account_url.starts_with("http://127.0.0.1");
    let mut current = validate_auto_avatar_url(url, account_url)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .https_only(!local_http)
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .new_agent();
    for _ in 0..=3 {
        let mut response = agent
            .get(&current)
            .header("accept", "image/png,image/jpeg,image/webp")
            .call()
            .ok()?;
        let status = response.status().as_u16();
        if (300..400).contains(&status) {
            let location = response.headers().get("location")?.to_str().ok()?;
            let next = url::Url::parse(&current).ok()?.join(location).ok()?;
            current = validate_auto_avatar_url(next.as_str(), account_url)?;
            continue;
        }
        if status != 200 {
            return None;
        }
        if let Some(content_type) = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
        {
            let mime = content_type
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if !matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/webp") {
                return None;
            }
        }
        let bytes = response
            .body_mut()
            .with_config()
            .limit((MAX_AUTO_AVATAR_FETCH_BYTES + 1) as u64)
            .read_to_vec()
            .ok()?;
        return fetched_avatar_data_url(&bytes).ok();
    }
    None
}

/// Sinyal avatar dari webview agent utama (popup tidak pernah sampai
/// sini). Halaman harus masih di host agent itu sendiri; chunk data
/// URL dirakit lalu divalidasi sama seperti avatar manual.
fn handle_avatar_signal(app: &AppHandle, account_id: &str, title: &str) {
    let Some(signal) = parse_avatar_message(title) else {
        return;
    };
    let account = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        match find_account(&inner, account_id) {
            Some(account) => account,
            None => return,
        }
    };
    if !auto_avatar_allowed(&account) {
        return;
    }
    // Navigasi ke situs lain tidak boleh mengganti avatar agent ini.
    let on_account_host = app
        .get_webview(&agent_label(account_id))
        .and_then(|w| w.url().ok())
        .is_some_and(|current| host_matches_account(current.as_str(), &account.url));
    if !on_account_host {
        return;
    }
    match signal {
        AvatarSignal::Chunk {
            id,
            seq,
            total,
            source,
            data,
        } => {
            let full = {
                let state = app.state::<AppState>();
                let mut inner = lock(&state);
                let stale = inner
                    .avatar_chunks
                    .get(account_id)
                    .is_some_and(|(assembler, at)| {
                        assembler.id() != id
                            || assembler.total() != total
                            || at.elapsed() > Duration::from_secs(120)
                    });
                if stale || !inner.avatar_chunks.contains_key(account_id) {
                    inner.avatar_chunks.insert(
                        account_id.to_string(),
                        (AvatarChunkAssembler::new(id.clone(), total), Instant::now()),
                    );
                }
                let (assembler, _) = inner.avatar_chunks.get_mut(account_id).unwrap();
                let full = assembler.push(seq, data);
                if full.is_some() {
                    inner.avatar_chunks.remove(account_id);
                }
                full
            };
            let Some(full) = full else { return };
            // Hash chunk harus cocok dengan isinya (dedupe jujur).
            if fnv1a64_hex(&full) != id {
                return;
            }
            if let Ok(clean) = validate_avatar_data_url(&full) {
                store_auto_avatar(
                    app,
                    account_id,
                    AutoAvatarRecord {
                        data_url: clean,
                        hash: id,
                        source,
                    },
                    None,
                );
            }
        }
        AvatarSignal::Url { url, hash, source } => {
            {
                let state = app.state::<AppState>();
                let mut inner = lock(&state);
                // Sudah tersimpan dari URL yang sama: tidak fetch lagi.
                if inner
                    .persisted
                    .account_auto_avatars
                    .get(account_id)
                    .is_some_and(|old| old.hash == hash)
                {
                    return;
                }
                // Throttle: URL sama maks sekali/10 menit, fetch apa
                // pun untuk agent ini maks sekali/10 detik.
                if let Some((last_hash, at)) = inner.avatar_fetch_at.get(account_id) {
                    let elapsed = at.elapsed();
                    if elapsed < Duration::from_secs(10)
                        || (last_hash == &hash && elapsed < Duration::from_secs(600))
                    {
                        return;
                    }
                }
                inner
                    .avatar_fetch_at
                    .insert(account_id.to_string(), (hash.clone(), Instant::now()));
            }
            // Fetch blocking di thread sendiri, UI tidak menunggu.
            let handle = app.clone();
            let account_id = account_id.to_string();
            let account_url = account.url.clone();
            std::thread::spawn(move || {
                if let Some(data_url) = fetch_auto_avatar(&url, &account_url) {
                    store_auto_avatar(
                        &handle,
                        &account_id,
                        AutoAvatarRecord {
                            data_url,
                            hash: hash.clone(),
                            source,
                        },
                        Some(&hash),
                    );
                }
            });
        }
    }
}

/// Zoom webview agent aktif: langkah float (keyboard 0.1, wheel/pinch
/// proporsional dari init.js), reset ke 100%, clamp 0.25-5 (PDF butuh
/// lebih lebar dari clamp lama 0.5-2.0), persisten per agent. Sesudah
/// set_zoom, pill persen (web: muncul lalu fade; PDF: toolbar tetap)
/// diupdate lewat eval __bywanZoomSet pada SETIAP zoom_active.
/// Catatan batas: viewer PDF internal WebView2 adalah halaman internal;
/// eval/script suntikan umumnya tidak jalan di sana, jadi toolbar tidak
/// tampil di viewer itu dan zoom-nya milik viewer. set_zoom tetap
/// diterapkan ke webview-nya dari sini.
fn zoom_active(app: &AppHandle, step: f64, reset: bool) {
    let (active_id, next) = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        let active_id = inner.persisted.active_id.clone();
        let current = inner.persisted.zoom.get(&active_id).copied().unwrap_or(1.0);
        let next = if reset {
            1.0
        } else {
            (current + step).clamp(0.25, 5.0)
        };
        // Bulatkan 3 desimal: langkah wheel float tidak menumpuk drift
        // di file persisten/persen.
        let next = (next * 1000.0).round() / 1000.0;
        // zoom-sync (langkah 0, tiap dokumen dimuat) tidak menulis file.
        if next != current {
            inner.persisted.zoom.insert(active_id.clone(), next);
            save_persisted(app, &inner);
        }
        (active_id, next)
    };
    if let Some(webview) = app.get_webview(&agent_label(&active_id)) {
        let _ = webview.set_zoom(next);
        let _ = webview.eval(format!(
            "window.__bywanZoomSet&&window.__bywanZoomSet({next})"
        ));
    }
}

// --- Unduhan ------------------------------------------------------------

fn open_path_external(path: &std::path::Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

fn reveal_in_folder(path: &std::path::Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        if let Some(parent) = path.parent() {
            open_path_external(parent);
        }
    }
}

fn handle_download_request(
    app: &AppHandle,
    account: &Account,
    url: &url::Url,
    destination: &mut PathBuf,
) {
    let dir = app
        .path()
        .download_dir()
        .unwrap_or_else(|_| data_dir(app).join("Downloads"));
    let _ = std::fs::create_dir_all(&dir);
    let suggested = destination
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty())
        .or_else(|| {
            url.path_segments()
                .and_then(|mut s| s.next_back().map(|s| s.to_string()))
        })
        .unwrap_or_else(|| "unduhan".into());
    let decoded = percent_decode(&suggested);
    let save_path = unique_save_path(&dir, &decoded, |p| p.exists());
    *destination = save_path.clone();

    let id = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.download_seq += 1;
        let id = format!("dl{}", inner.download_seq);
        inner.downloads.insert(
            id.clone(),
            DownloadRecord {
                account_id: account.id.clone(),
                filename: save_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                path: save_path.clone(),
                state: "progressing".into(),
            },
        );
        id
    };
    show_popout(
        app,
        account,
        &format!(
            "Mengunduh {}",
            save_path.file_name().unwrap_or_default().to_string_lossy()
        ),
        "0 B terunduh · klik untuk buka folder",
        Some((&id, "progressing")),
        true,
    );

    // Tauri hanya memberi requested/finished; progres dari polling
    // ukuran file tujuan tiap detik sampai selesai/gagal.
    // Polling HANYA menampilkan ulang selagi ukuran bertambah.
    // Kalau ukuran diam 30 detik, unduhan dianggap berakhir di
    // sisi file (event Finished kadang tidak cocok path-nya /
    // tidak terkirim) — tandai selesai/gagal dan tampilkan kartu
    // akhir sekali yang hilang sendiri 8 detik, bukan kartu
    // progres sticky yang muncul terus.
    let handle = app.clone();
    let account = account.clone();
    std::thread::spawn(move || {
        let mut last_size: u64 = 0;
        let mut stall_secs: u32 = 0;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let (record, done, dismissed) = {
                let state = handle.state::<AppState>();
                let inner = lock(&state);
                match inner.downloads.get(&id) {
                    Some(r) => (
                        r.clone(),
                        r.state != "progressing",
                        inner.dismissed_downloads.contains(&id),
                    ),
                    None => return,
                }
            };
            if done || dismissed {
                return;
            }
            let received = std::fs::metadata(&record.path)
                .map(|m| m.len())
                .unwrap_or(0);
            if received > last_size {
                last_size = received;
                stall_secs = 0;
                show_popout(
                    &handle,
                    &account,
                    &format!("Mengunduh {}", record.filename),
                    &format!("{} \u{b7} klik untuk buka folder", progress_text(received)),
                    Some((&id, "progressing")),
                    true,
                );
                continue;
            }
            stall_secs += 1;
            if stall_secs >= 30 {
                // Berakhir tanpa event Finished: serahkan ke jalur
                // selesai yang sama (kartu akhir 8 detik).
                handle_download_finished(
                    &handle,
                    &account,
                    Some(record.path.clone()),
                    received > 0,
                );
                return;
            }
        }
    });
}
fn handle_download_finished(
    app: &AppHandle,
    account: &Account,
    path: Option<PathBuf>,
    success: bool,
) {
    let record = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        // Cocokkan path persis dulu; kalau path event beda dari
        // path tujuan yang dicatat (pernah terjadi), ambil unduhan
        // progressing milik agent ini supaya kartu progres tidak
        // nyangkut menunggu event yang tidak akan cocok.
        let exact_id = inner
            .downloads
            .iter()
            .find(|(_, r)| {
                r.account_id == account.id
                    && r.state == "progressing"
                    && path.as_ref().map(|p| p == &r.path).unwrap_or(false)
            })
            .map(|(id, _)| id.clone());
        let fallback_id = exact_id.clone().or_else(|| {
            inner
                .downloads
                .iter()
                .find(|(_, r)| r.account_id == account.id && r.state == "progressing")
                .map(|(id, _)| id.clone())
        });
        let found = fallback_id.and_then(|fid| {
            inner
                .downloads
                .get_mut(&fid)
                .map(|r| (fid.clone(), r))
        });
        match found {
            Some((id, r)) => {
                let id = id.clone();
                r.state = if success {
                    "completed".into()
                } else {
                    "failed".into()
                };
                if let Some(p) = &path {
                    r.path = p.clone();
                }
                Some((id.clone(), r.clone()))
            }
            None => None,
        }
    };
    let Some((id, record)) = record else { return };
    let received = std::fs::metadata(&record.path)
        .map(|m| m.len())
        .unwrap_or(0);
    let background = !app_focused(app) || main_minimized(app);
    if success {
        let body = format!(
            "{} tersimpan di Downloads · klik untuk buka file",
            format_bytes(received)
        );
        show_popout(
            app,
            account,
            &format!("Unduhan selesai: {}", record.filename),
            &body,
            Some((&id, "completed")),
            false,
        );
        if background {
            show_system_notification(
                app,
                account,
                &format!("Unduhan selesai: {}", record.filename),
                &body,
            );
        }
    } else {
        let body = format!(
            "Unduhan gagal ({} terunduh) · klik untuk buka folder Downloads",
            format_bytes(received)
        );
        show_popout(
            app,
            account,
            &format!("Unduhan gagal: {}", record.filename),
            &body,
            Some((&id, "failed")),
            false,
        );
        if background {
            show_system_notification(
                app,
                account,
                &format!("Unduhan gagal: {}", record.filename),
                &body,
            );
        }
    }
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

// --- Webview agent ------------------------------------------------------

/// Popup (window.open / target=_blank / halaman koneksi) dari agent:
/// http/https/about/blob dibuat sebagai jendela popup di dalam app
/// dengan environment + folder sesi agent yang sama, jadi sesi login
/// ikut dan hubungan opener tetap hidup (halaman yang membuka
/// about:blank lalu mengarahkannya sendiri tetap bekerja).
/// mailto/tel/sms sengaja ke aplikasi luar; skema lain ditolak
/// diam-diam. TIDAK PERNAH melempar about:/skema asing ke OS —
/// itu yang memicu dialog Windows "Get an app to open this
/// 'about' link" dan laporan "allow pop-ups" dari halaman.
fn handle_new_window(
    app: &AppHandle,
    account: &Account,
    profile_dir: &PathBuf,
    url: url::Url,
    features: Option<NewWindowFeatures>,
) -> NewWindowResponse<tauri::Wry> {
    match url_action(url.scheme()) {
        UrlAction::External => {
            open_path_external(std::path::Path::new(url.as_str()));
            return NewWindowResponse::Deny;
        }
        UrlAction::Deny => return NewWindowResponse::Deny,
        UrlAction::InApp => {}
    }
    // Setting link eksternal: tab baru ke host lain dibuka di
    // browser bawaan sistem; popup login tetap di app (sesi ikut).
    {
        let state = app.state::<AppState>();
        let enabled = lock(&state).persisted.open_links_external;
        if should_open_external(enabled, url.as_str(), &account.url) {
            open_path_external(std::path::Path::new(url.as_str()));
            return NewWindowResponse::Deny;
        }
    }
    let seq = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.popup_seq += 1;
        inner.popup_seq
    };
    let app_dl = app.clone();
    let account_dl = account.clone();
    let app_title = app.clone();
    let account_title = account.clone();
    let app_popup = app.clone();
    let account_popup = account.clone();
    let profile_popup = profile_dir.clone();
    #[allow(unused_mut)]
    let mut builder = tauri::WebviewWindowBuilder::new(
        app,
        format!("popup-{}-{seq}", account.id),
        WebviewUrl::External(url),
    )
    .title("Bywan Agent")
    .inner_size(520.0, 680.0)
    .data_directory(profile_dir.clone())
    .initialization_script(INIT_SCRIPT)
    .on_navigation(move |url| match url_action(url.scheme()) {
        UrlAction::InApp => true,
        UrlAction::External => {
            open_path_external(std::path::Path::new(url.as_str()));
            false
        }
        UrlAction::Deny => false,
    })
    .on_new_window(move |url, features| {
        handle_new_window(&app_popup, &account_popup, &profile_popup, url, Some(features))
    })
    .on_document_title_changed(move |_window, title| {
        if title.starts_with(LINK_PREFIX) {
            handle_link_signal(&app_title, &account_title, &title);
        } else if let Some(signal) = parse_signal_message(&title) {
            handle_signal(&app_title, &account_title.id, signal);
        }
    })
    .on_download(move |_webview, event| {
        match event {
            DownloadEvent::Requested { url, destination } => {
                handle_download_request(&app_dl, &account_dl, &url, destination);
            }
            DownloadEvent::Finished { path, success, .. } => {
                handle_download_finished(&app_dl, &account_dl, path, success);
            }
            _ => {}
        }
        true
    });
    if let Some(features) = features {
        builder = builder.window_features(features);
    }
    #[cfg(windows)]
    {
        let environment = {
            let state = app.state::<AppState>();
            let inner = lock(&state);
            inner.environments.get(&account.id).cloned()
        };
        if let Some(environment) = environment {
            builder = builder.with_environment(environment.0);
        }
    }
    match builder.build() {
        Ok(window) => NewWindowResponse::Create { window },
        Err(_) => NewWindowResponse::Deny,
    }
}

fn ensure_agent_webview(app: &AppHandle, account: &Account) -> Result<(), String> {
    // Lazy: hanya agent yang dibuka yang dibuat (startup hanya aktif).
    // add_child WebView2 wajib thread utama; command async berjalan di
    // thread runtime, jadi lempar ke main dan tunggu hasilnya di sana.
    let on_main = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        inner
            .main_thread_id
            .map(|id| id == std::thread::current().id())
            .unwrap_or(true)
    };
    if !on_main {
        if app.get_webview(&agent_label(&account.id)).is_some() {
            return Ok(());
        }
        let (tx, rx) = mpsc::channel();
        let handle = app.clone();
        let account = account.clone();
        app.run_on_main_thread(move || {
            let _ = tx.send(ensure_agent_webview_on_main(&handle, &account));
        })
        .map_err(|e| e.to_string())?;
        return rx
            .recv_timeout(Duration::from_secs(30))
            .map_err(|_| "Pembuatan webview agent timeout.".to_string())?;
    }
    ensure_agent_webview_on_main(app, account)
}

fn ensure_agent_webview_on_main(app: &AppHandle, account: &Account) -> Result<(), String> {
    let label = agent_label(&account.id);
    if app.get_webview(&label).is_some() {
        return Ok(());
    }
    let window = app.get_window("main").ok_or("Jendela utama belum siap.")?;
    let size = window.inner_size().map_err(|e| e.to_string())?;
    let profile_dir = profiles_dir(app).join(&account.profile);
    let _ = std::fs::create_dir_all(&profile_dir);
    // Tab Talk: config Supabase diteruskan sekali lewat fragment
    // saat webview dibuat (halaman menyimpannya lalu menghapus
    // fragment). URL tersimpan account tetap halaman polos.
    let launch_url = if account.id == TALK_ID {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        talk_launch_url(
            &inner.persisted.talk_url,
            &inner.persisted.talk_anon_key,
            inner.persisted.theme_style,
            inner.persisted.theme,
            &inner.persisted.language,
            &talk_avatars(&inner),
        )
    } else {
        // Renderer pernah di-unload hemat memori: kembali ke URL
        // terakhir agent ini (riwayat shell), bukan halaman awal.
        // Sesi login tetap dari folder profil yang sama.
        let state = app.state::<AppState>();
        let inner = lock(&state);
        inner
            .history
            .get(&account.id)
            .and_then(|(urls, idx)| urls.get(*idx).cloned())
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
            .unwrap_or_else(|| account.url.clone())
    };
    let url: url::Url = launch_url.parse().map_err(|_| "URL agent tidak valid.")?;

    let app_nav = app.clone();
    let account_nav = account.clone();
    let app_load = app.clone();
    let account_load = account.clone();
    let app_title = app.clone();
    let account_title = account.clone();
    let app_download = app.clone();
    let account_download = account.clone();
    let app_popup = app.clone();
    let account_popup = account.clone();
    let profile_popup = profile_dir.clone();

    // Deteksi avatar hanya di webview agent utama ini: host agent
    // disuntikkan supaya init.js tahu halaman mana yang boleh
    // melaporkan avatar. Popup (handle_new_window) memakai
    // INIT_SCRIPT polos tanpa host, jadi tidak pernah melaporkan.
    // Halaman library/artifact Muse (mis. panel Grup) bukan halaman
    // agent: avatar di sana milik peserta lain, jadi tidak dideteksi.
    let avatar_host = if account.id == TALK_ID || url.path().starts_with("/library/") {
        String::new()
    } else {
        url.host_str().unwrap_or_default().to_string()
    };
    // __bywanAgentWebview menandai webview agent utama: hanya di sini
    // init.js mencegat shortcut/Ctrl+wheel dan menampilkan toolbar PDF.
    // Popup login memakai INIT_SCRIPT polos tanpa tanda ini, jadi
    // Ctrl+wheel di popup tetap perilaku bawaan WebView2.
    let init_script = format!(
        "window.__bywanAvatarHost = {};\nwindow.__bywanAgentWebview = true;\n{}",
        serde_json::to_string(&avatar_host).unwrap_or_else(|_| "\"\"".into()),
        INIT_SCRIPT
    );
    let mut builder = WebviewBuilder::new(&label, WebviewUrl::External(url))
        .data_directory(profile_dir)
        .initialization_script(init_script)
        .auto_resize()
        .on_navigation(move |url| {
            // Setting link eksternal: klik link ke host lain dibuka
            // di browser bawaan; host agent/subdomain + login tetap.
            {
                let state = app_nav.state::<AppState>();
                let enabled = lock(&state).persisted.open_links_external;
                if should_open_external(enabled, url.as_str(), &account_nav.url) {
                    open_path_external(std::path::Path::new(url.as_str()));
                    return false;
                }
            }
            if url_action(url.scheme()) == UrlAction::InApp {
                let state = app_nav.state::<AppState>();
                let mut inner = lock(&state);
                let entry = inner
                    .history
                    .entry(account_nav.id.clone())
                    .or_insert_with(|| (Vec::new(), 0));
                // Fragment config Talk tidak masuk riwayat shell.
                let url_text = history_url(&account_nav.id, url.as_str());
                if entry.0.get(entry.1) != Some(&url_text) {
                    entry.0.truncate(entry.1 + 1);
                    entry.0.push(url_text);
                    entry.1 = entry.0.len() - 1;
                }
                drop(inner);
                push_state(&app_nav);
                true
            } else {
                // Hanya mailto/tel/sms yang sengaja ke aplikasi luar;
                // skema lain ditolak, tidak pernah dilempar ke OS.
                if url_action(url.scheme()) == UrlAction::External {
                    open_path_external(std::path::Path::new(url.as_str()));
                }
                false
            }
        })
        .on_page_load(move |_webview, payload| {
            // KRITIS: push_state mengambil lock yang sama. Versi 4.0.0
            // memanggilnya selagi guard hidup = deadlock permanen pada
            // page-load pertama, jendela "Not Responding".
            let changed = {
                let state = app_load.state::<AppState>();
                let mut inner = lock(&state);
                let loading = payload.event() == PageLoadEvent::Started;
                let changed = inner.loading.get(&account_load.id) != Some(&loading);
                inner.loading.insert(account_load.id.clone(), loading);
                changed && inner.persisted.active_id == account_load.id
            };
            if changed {
                push_state(&app_load);
            }
        })
        .on_document_title_changed(move |_webview, title| {
            if title.starts_with(LINK_PREFIX) {
                handle_link_signal(&app_title, &account_title, &title);
            } else if title.starts_with(AVATAR_PREFIX) {
                handle_avatar_signal(&app_title, &account_title.id, &title);
            } else if let Some(signal) = parse_signal_message(&title) {
                handle_signal(&app_title, &account_title.id, signal);
            } else if let Some(json) = title.strip_prefix(SHORTCUT_PREFIX) {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(json) {
                    if let Some(key) = value.get("key").and_then(|v| v.as_str()) {
                        let step = value.get("step").and_then(|v| v.as_f64());
                        handle_shortcut(&app_title, key, step);
                    }
                }
            }
        })
        .on_download(move |_webview, event| {
            match event {
                DownloadEvent::Requested { url, destination } => {
                    handle_download_request(&app_download, &account_download, &url, destination);
                }
                DownloadEvent::Finished { path, success, .. } => {
                    handle_download_finished(&app_download, &account_download, path, success);
                }
                _ => {}
            }
            true
        })
        .on_new_window(move |url, features| {
            handle_new_window(&app_popup, &account_popup, &profile_popup, url, Some(features))
        });
    // WhatsApp Web menolak UA lama; profil WhatsApp saja UA desktop
    // Chrome mutakhir (dicek 2026-12-08: stable 158, samakan
    // APK + Qt). Agent lain UA bawaan WebView2.
    if account.service == "whatsapp"
        || account.url.contains("web.whatsapp.com")
    {
        builder = builder.user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
             AppleWebKit/537.36 (KHTML, like Gecko) \
             Chrome/158.0.0.0 Safari/537.36",
        );
    }

    let webview = window
        .add_child(
            builder,
            LogicalPosition::new(0.0, 0.0),
            PhysicalSize::new(size.width, size.height),
        )
        .map_err(|e| e.to_string())?;

    #[cfg(windows)]
    {
        let handle = app.clone();
        let account_id = account.id.clone();
        let _ = webview.with_webview(move |platform| {
            let state = handle.state::<AppState>();
            lock(&state)
                .environments
                .insert(account_id, SendEnv(platform.environment()));
        });
    }
    let zoom = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        inner.persisted.zoom.get(&account.id).copied()
    };
    if let Some(zoom) = zoom {
        let _ = webview.set_zoom(zoom.clamp(0.25, 5.0));
    }
    Ok(())
}

/// Tutup mesin (webview + environment WebView2) satu agent untuk hemat
/// memori. Folder sesi tidak disentuh; dibuka lagi = muat ulang dan
/// login tetap. Agent yang ditutup tidak memberi sinyal notifikasi
/// sampai dibuka lagi (jujur di Pengaturan).
fn close_agent_webview(app: &AppHandle, id: &str) -> bool {
    let Some(webview) = app.get_webview(&agent_label(id)) else {
        return false;
    };
    if webview.close().is_err() {
        return false;
    }
    let state = app.state::<AppState>();
    let mut inner = lock(&state);
    inner.loading.remove(id);
    // history TIDAK dihapus: URL terakhir dipakai memulihkan
    // halaman saat renderer dibuat lagi sesudah unload.
    #[cfg(windows)]
    inner.environments.remove(id);
    drop(inner);
    push_state(app);
    true
}

/// Sapu hemat memori: satu renderer aktif saja. Agent tidak aktif
/// idle lewat grace ditutup semua; jendela diminimize lama, agent
/// aktif pun ditutup dan dibuka lagi saat restore. Unduhan
/// berjalan tidak diganggu.
fn memory_saver_sweep(app: &AppHandle) {
    let (enabled, active_id, idle, downloading) = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        let idle: Vec<(String, u64)> = accounts(&inner)
            .iter()
            .filter(|a| app.get_webview(&agent_label(&a.id)).is_some())
            .map(|a| {
                let secs = inner
                    .last_used
                    .get(&a.id)
                    .map(|at| at.elapsed().as_secs())
                    .unwrap_or(0);
                (a.id.clone(), secs)
            })
            .collect();
        let downloading: Vec<String> = inner
            .downloads
            .values()
            .filter(|d| d.state == "progressing")
            .map(|d| d.account_id.clone())
            .collect();
        (
            inner.persisted.memory_saver,
            inner.persisted.active_id.clone(),
            idle,
            downloading,
        )
    };
    if !enabled {
        return;
    }
    for id in memory_saver_candidates(&active_id, &idle, &downloading) {
        close_agent_webview(app, &id);
    }
    // Minimized lama: tutup renderer aktif juga (nol renderer
    // agent). minimized_since dicatat handler window event.
    let minimized_secs = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        inner
            .minimized_since
            .map(|at| at.elapsed().as_secs())
            .unwrap_or(0)
    };
    if main_minimized(app)
        && minimized_unload_due(minimized_secs, downloading.contains(&active_id))
    {
        close_agent_webview(app, &active_id);
    }
}

fn layout_agent_webviews(app: &AppHandle) {
    let Some(window) = app.get_window("main") else {
        return;
    };
    let Ok(size) = window.inner_size() else {
        return;
    };
    let (active_id, roster) = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        (inner.persisted.active_id.clone(), accounts(&inner))
    };
    for account in roster {
        if let Some(webview) = app.get_webview(&agent_label(&account.id)) {
            let _ = webview.set_position(PhysicalPosition::new(0, 0));
            let _ = webview.set_size(PhysicalSize::new(size.width, size.height));
            if account.id == active_id {
                let _ = webview.show();
            } else {
                let _ = webview.hide();
            }
        }
    }
}

fn close_overlay_inner(app: &AppHandle) {
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.overlay_kind = None;
    }
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.hide();
    }
    push_state(app);
}

fn open_overlay_inner(app: &AppHandle, kind: &str) {
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.overlay_kind = Some(kind.to_string());
    }
    position_overlay(app);
    let _ = app.emit_to("overlay", "overlay-kind", kind);
    push_state(app);
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.show();
        let _ = overlay.set_focus();
    }
}

fn toggle_overlay_inner(app: &AppHandle, kind: &str) -> serde_json::Value {
    if kind != "agents" && kind != "settings" {
        return serde_json::json!({ "ok": false });
    }
    let (current, blur_recent) = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        let blur_recent = inner
            .last_blur_close
            .as_ref()
            .is_some_and(|(k, at)| k == kind && at.elapsed() < Duration::from_millis(300));
        (inner.overlay_kind.clone(), blur_recent)
    };
    if current.as_deref() == Some(kind) {
        close_overlay_inner(app);
        return serde_json::json!({ "ok": true, "overlayKind": null });
    }
    if blur_recent {
        return serde_json::json!({ "ok": true, "overlayKind": current });
    }
    open_overlay_inner(app, kind);
    serde_json::json!({ "ok": true, "overlayKind": kind })
}

fn switch_account_inner(app: &AppHandle, id: &str) -> Result<serde_json::Value, String> {
    let account = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        let account = find_account(&inner, id).ok_or("Akun tidak dikenal.")?;
        let previous = inner.persisted.active_id.clone();
        inner.last_used.insert(previous, Instant::now());
        inner.last_used.insert(account.id.clone(), Instant::now());
        inner.persisted.active_id = account.id.clone();
        inner.persisted.unread.retain(|u| u != &account.id);
        save_persisted(app, &inner);
        account
    };
    // Pembuatan webview di thread terpisah: di Windows add_child bisa
    // deadlock dari command sinkron, jadi command ini async dan
    // pembuatan tetap lewat jalur ini sesudah state tersimpan.
    ensure_agent_webview(app, &account)?;
    layout_agent_webviews(app);
    close_overlay_inner(app);
    if let Some(webview) = app.get_webview(&agent_label(&account.id)) {
        let _ = webview.set_focus();
    }
    push_state(app);
    Ok(serde_json::json!({ "ok": true, "activeId": account.id }))
}

// --- Commands shell -----------------------------------------------------

#[tauri::command]
fn get_state(app: AppHandle) -> serde_json::Value {
    let dark = system_dark(&app);
    let roster_ids: Vec<String> = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        accounts(&inner).iter().map(|a| a.id.clone()).collect()
    };
    let created: std::collections::HashSet<String> = roster_ids
        .into_iter()
        .filter(|id| app.get_webview(&agent_label(id)).is_some())
        .collect();
    let state = app.state::<AppState>();
    let inner = lock(&state);
    public_state(&app, &inner, dark, &created)
}

#[tauri::command]
async fn switch_account(app: AppHandle, id: String) -> Result<serde_json::Value, String> {
    switch_account_inner(&app, &id)
}

#[tauri::command]
async fn add_custom_account(
    app: AppHandle,
    input: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let name = input.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let url = input.get("url").and_then(|v| v.as_str()).unwrap_or("");
    let service = sanitize_service(input.get("preset").and_then(|v| v.as_str()).unwrap_or(""));
    let note = validate_note(input.get("note").and_then(|v| v.as_str()).unwrap_or(""));
    let (name, url) = match validate_custom_input(name, url) {
        Ok(v) => v,
        Err(error) => return Ok(serde_json::json!({ "ok": false, "error": error })),
    };
    let service = if service == "custom" {
        service_for_url(&url)
    } else {
        service
    };
    let id = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        if inner.persisted.custom_accounts.len() >= MAX_CUSTOM_ACCOUNTS {
            return Ok(serde_json::json!({
                "ok": false,
                "error": format!("Agent custom sudah maksimal {MAX_CUSTOM_ACCOUNTS}."),
            }));
        }
        let existing: Vec<String> = accounts(&inner).iter().map(|a| a.id.clone()).collect();
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        let id = generate_custom_id(&existing, seed);
        inner.persisted.custom_accounts.push(CustomRecord {
            id: id.clone(),
            name,
            url,
            service,
            note: note.clone(),
        });
        if note.is_empty() {
            inner.persisted.account_notes.remove(&id);
        } else {
            inner.persisted.account_notes.insert(id.clone(), note);
        }
        save_persisted(&app, &inner);
        id
    };
    push_state(&app);
    switch_account_inner(&app, &id)?;
    Ok(serde_json::json!({ "ok": true, "id": id }))
}

#[tauri::command]
async fn update_custom_account(
    app: AppHandle,
    id: String,
    input: serde_json::Value,
) -> Result<serde_json::Value, String> {
    if !is_custom_id(&id) {
        return Ok(
            serde_json::json!({ "ok": false, "error": "Agent bawaan hanya bisa diganti namanya." }),
        );
    }
    let name = input.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let url = input.get("url").and_then(|v| v.as_str()).unwrap_or("");
    let (name, url) = match validate_custom_input(name, url) {
        Ok(v) => v,
        Err(error) => return Ok(serde_json::json!({ "ok": false, "error": error })),
    };
    let url_changed = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        let Some(record) = inner
            .persisted
            .custom_accounts
            .iter_mut()
            .find(|r| r.id == id)
        else {
            return Ok(
                serde_json::json!({ "ok": false, "error": "Agent custom tidak ditemukan." }),
            );
        };
        let changed = record.url != url;
        let host_changed = host_of(&record.url) != host_of(&url);
        record.name = name;
        record.url = url.clone();
        record.note = validate_note(input.get("note").and_then(|v| v.as_str()).unwrap_or(""));
        if record.note.is_empty() {
            inner.persisted.account_notes.remove(&id);
        } else {
            let note = record.note.clone();
            inner.persisted.account_notes.insert(id.clone(), note);
        }
        let service = sanitize_service(input.get("preset").and_then(|v| v.as_str()).unwrap_or(""));
        record.service = if service == "custom" {
            service_for_url(&url)
        } else {
            service
        };
        if host_changed {
            // Pindah layanan: avatar otomatis lama bukan milik agent
            // ini lagi; deteksi di halaman baru yang mengisi ulang.
            // Avatar manual pilihan pengguna tetap dipertahankan.
            inner.persisted.account_auto_avatars.remove(&id);
        }
        save_persisted(&app, &inner);
        changed
    };
    // Id/folder sesi tidak berubah: login tetap sama sesudah edit.
    if url_changed {
        if let Some(webview) = app.get_webview(&agent_label(&id)) {
            if let Ok(parsed) = url.parse() {
                let _ = webview.navigate(parsed);
            }
        }
    }
    push_state(&app);
    Ok(serde_json::json!({ "ok": true, "id": id }))
}

/// Rename agent apa pun, termasuk bawaan. Hanya nama tampil yang
/// berubah dan tersimpan; id, URL, dan folder sesi tetap, jadi login
/// tidak disentuh. Custom menyimpan namanya di record custom.
#[tauri::command]
async fn rename_account(
    app: AppHandle,
    id: String,
    name: String,
    note: Option<String>,
) -> Result<serde_json::Value, String> {
    let name = match validate_name(&name) {
        Ok(v) => v,
        Err(error) => return Ok(serde_json::json!({ "ok": false, "error": error })),
    };
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        if is_custom_id(&id) {
            let Some(record) = inner
                .persisted
                .custom_accounts
                .iter_mut()
                .find(|r| r.id == id)
            else {
                return Ok(serde_json::json!({ "ok": false, "error": "Agent tidak ditemukan." }));
            };
            record.name = name;
            if let Some(note) = &note {
                record.note = validate_note(note);
            }
        } else if inner
            .persisted
            .builtin_ids
            .as_deref()
            .unwrap_or(&[])
            .contains(&id)
        {
            inner.persisted.account_names.insert(id.clone(), name);
        } else {
            return Ok(serde_json::json!({ "ok": false, "error": "Agent tidak ditemukan." }));
        }
        if let Some(note) = &note {
            let clean = validate_note(note);
            if clean.is_empty() {
                inner.persisted.account_notes.remove(&id);
            } else {
                inner.persisted.account_notes.insert(id.clone(), clean);
            }
        }
        save_persisted(&app, &inner);
    }
    push_state(&app);
    Ok(serde_json::json!({ "ok": true, "id": id }))
}

/// Pasang/hapus avatar manual agent apa pun (bawaan termasuk Muse,
/// dan custom), dari form edit. Avatar data URL gambar kecil hasil
/// kecilkan UI; None/kosong = hapus manual, tampil kembali avatar
/// otomatis hasil deteksi halaman (atau ikon merek kalau belum ada).
/// Manual selalu menimpa otomatis. Kuncinya id agent, jadi
/// rename/restart tidak menghilangkan avatar dan sesi login tidak
/// disentuh.
#[tauri::command]
async fn set_account_avatar(
    app: AppHandle,
    id: String,
    avatar: Option<String>,
) -> Result<serde_json::Value, String> {
    let clean = match avatar.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(value) => match validate_avatar_data_url(value) {
            Ok(v) => Some(v),
            Err(error) => return Ok(serde_json::json!({ "ok": false, "error": error })),
        },
    };
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        if find_account(&inner, &id).is_none() {
            return Ok(serde_json::json!({ "ok": false, "error": "Agent tidak ditemukan." }));
        }
        match clean {
            Some(value) => {
                inner.persisted.account_avatars.insert(id.clone(), value);
            }
            None => {
                inner.persisted.account_avatars.remove(&id);
            }
        }
        save_persisted(&app, &inner);
    }
    push_state(&app);
    Ok(serde_json::json!({ "ok": true, "id": id }))
}

#[tauri::command]
async fn delete_custom_account(
    app: AppHandle,
    id: String,
    delete_session: bool,
) -> Result<serde_json::Value, String> {
    if !is_custom_id(&id) {
        return Ok(serde_json::json!({ "ok": false, "error": "Agent bawaan tidak bisa dihapus." }));
    }
    let was_active = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        if !inner.persisted.custom_accounts.iter().any(|r| r.id == id) {
            return Ok(
                serde_json::json!({ "ok": false, "error": "Agent custom tidak ditemukan." }),
            );
        }
        inner.persisted.active_id == id
    };
    if was_active {
        let fallback = {
            let state = app.state::<AppState>();
            let inner = lock(&state);
            accounts(&inner)
                .into_iter()
                .find(|a| a.id != id)
                .map(|a| a.id)
        };
        if let Some(fallback) = fallback {
            switch_account_inner(&app, &fallback)?;
        }
    }
    if let Some(webview) = app.get_webview(&agent_label(&id)) {
        let _ = webview.close();
    }
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.persisted.custom_accounts.retain(|r| r.id != id);
        inner.persisted.account_notes.remove(&id);
        inner.persisted.account_avatars.remove(&id);
        inner.persisted.account_auto_avatars.remove(&id);
        inner.persisted.unread.retain(|u| u != &id);
        inner.persisted.zoom.remove(&id);
        save_persisted(&app, &inner);
    }
    let mut session_cleared = false;
    if delete_session {
        // Tunggu WebView2 melepas folder sesinya sebelum menghapus.
        std::thread::sleep(Duration::from_millis(500));
        session_cleared = std::fs::remove_dir_all(profiles_dir(&app).join(&id)).is_ok();
    }
    push_state(&app);
    Ok(serde_json::json!({ "ok": true, "id": id, "sessionCleared": session_cleared }))
}

#[tauri::command]
fn nav(app: AppHandle, action: String) -> serde_json::Value {
    let active_id = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        let active_id = inner.persisted.active_id.clone();
        if let Some((stack, index)) = inner.history.get_mut(&active_id) {
            match action.as_str() {
                "back" if *index > 0 => *index -= 1,
                "forward" if *index + 1 < stack.len() => *index += 1,
                _ => {}
            }
        }
        active_id
    };
    if let Some(webview) = app.get_webview(&agent_label(&active_id)) {
        match action.as_str() {
            "back" => {
                let _ = webview.eval("history.back()");
            }
            "forward" => {
                let _ = webview.eval("history.forward()");
            }
            "reload" => {
                let _ = webview.reload();
            }
            _ => {}
        }
    }
    push_state(&app);
    serde_json::json!({ "ok": true })
}

#[tauri::command]
fn open_external(app: AppHandle) -> serde_json::Value {
    let (active_id, fallback) = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        let active = find_account(&inner, &inner.persisted.active_id);
        (
            inner.persisted.active_id.clone(),
            active
                .map(|a| a.url)
                .unwrap_or_else(|| "https://muse.ai".into()),
        )
    };
    let url = app
        .get_webview(&agent_label(&active_id))
        .and_then(|w| w.url().ok())
        .map(|u| u.to_string())
        .unwrap_or(fallback);
    open_path_external(std::path::Path::new(&url));
    serde_json::json!({ "ok": true })
}

#[tauri::command]
fn toggle_overlay(app: AppHandle, kind: String) -> serde_json::Value {
    toggle_overlay_inner(&app, &kind)
}

#[tauri::command]
fn close_overlay(app: AppHandle) -> serde_json::Value {
    close_overlay_inner(&app);
    serde_json::json!({ "ok": true })
}

#[tauri::command]
fn move_button(app: AppHandle, dx: i32, dy: i32) -> serde_json::Value {
    let Some(content) = main_content_rect(&app) else {
        return serde_json::json!({ "ok": false });
    };
    let pos = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        let current = clamp_button_pos(inner.persisted.button_pos, content.width, content.height);
        let next = clamp_button_pos(
            Some((current.0 + dx, current.1 + dy)),
            content.width,
            content.height,
        );
        inner.persisted.button_pos = Some(next);
        save_persisted(&app, &inner);
        next
    };
    position_button(&app);
    position_popout(&app);
    let overlay_open = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        inner.overlay_kind.is_some()
    };
    if overlay_open {
        position_overlay(&app);
    }
    serde_json::json!({ "ok": true, "buttonPos": { "x": pos.0, "y": pos.1 } })
}

#[tauri::command]
fn set_notifications(app: AppHandle, enabled: bool) -> serde_json::Value {
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.persisted.notifications = enabled;
        if !enabled {
            inner.persisted.unread.clear();
        }
        save_persisted(&app, &inner);
    }
    if !enabled {
        hide_popout(&app);
    }
    push_state(&app);
    serde_json::json!({ "ok": true, "notificationsEnabled": enabled })
}

#[tauri::command]
fn set_memory_saver(app: AppHandle, enabled: bool) -> serde_json::Value {
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.persisted.memory_saver = enabled;
        save_persisted(&app, &inner);
    }
    if enabled {
        memory_saver_sweep(&app);
    }
    push_state(&app);
    serde_json::json!({ "ok": true, "memorySaverEnabled": enabled })
}

/// Tutup mesin agent manual dari daftar (bukan agent aktif).
#[tauri::command]
fn set_open_links_external(app: AppHandle, enabled: bool) -> serde_json::Value {
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.persisted.open_links_external = enabled;
        save_persisted(&app, &inner);
    }
    push_state(&app);
    serde_json::json!({ "ok": true, "openLinksExternal": enabled })
}

/// Aksi menu konteks link dari init.js (klik kanan link di halaman
/// agent): external = browser bawaan, inapp = popup sesi sama.
fn handle_link_signal(app: &AppHandle, account: &Account, title: &str) {
    let Some(json) = title.strip_prefix(LINK_PREFIX) else { return };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return };
    let (Some(action), Some(url)) = (
        value.get("action").and_then(|v| v.as_str()),
        value.get("url").and_then(|v| v.as_str()),
    ) else { return };
    let Ok(parsed) = url::Url::parse(url) else { return };
    if !matches!(parsed.scheme(), "http" | "https") { return; }
    match action {
        "external" => open_path_external(std::path::Path::new(parsed.as_str())),
        "inapp" => {
            let profile_dir = profiles_dir(app).join(&account.profile);
            let _ = handle_new_window(
                app, account, &profile_dir, parsed,
                None);
        }
        _ => {}
    }
}

#[tauri::command]
fn close_agent(app: AppHandle, id: String) -> serde_json::Value {
    let active = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        inner.persisted.active_id.clone()
    };
    if id == active {
        return serde_json::json!({ "ok": false, "error": "Agent aktif tidak bisa ditutup." });
    }
    serde_json::json!({ "ok": close_agent_webview(&app, &id) })
}

/// Muat ulang tab Talk yang sudah hidup dengan fragment config +
/// tema terbaru, supaya tema Talk langsung mengikuti tema app
/// tanpa menunggu webview dibuat ulang. Sesi/config Talk ada di
/// localStorage profilnya, jadi reload tidak mengulang login.
/// Lock dilepas sebelum navigate (pola set_talk_config).
/// Peta nama agent -> avatar efektif (data URL) untuk autosync
/// foto ke Talk lewat fragment talk_launch_url. Talk sendiri
/// yang mencocokkan nama ke anggotanya.
fn talk_avatars(inner: &Inner) -> std::collections::HashMap<String, String> {
    accounts(inner)
        .iter()
        .filter(|a| a.id != TALK_ID)
        .filter_map(|a| {
            effective_avatar(
                inner.persisted.account_avatars.get(&a.id),
                inner.persisted.account_auto_avatars.get(&a.id),
                auto_avatar_allowed(a),
            )
            .map(|data| (a.name.clone(), data.clone()))
        })
        .collect()
}

fn reload_talk_webview(app: &AppHandle) {
    let launch = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        talk_launch_url(
            &inner.persisted.talk_url,
            &inner.persisted.talk_anon_key,
            inner.persisted.theme_style,
            inner.persisted.theme,
            &inner.persisted.language,
            &talk_avatars(&inner),
        )
    };
    if let Some(webview) = app.get_webview(&agent_label(TALK_ID)) {
        if let Ok(parsed) = launch.parse::<url::Url>() {
            let _ = webview.navigate(parsed);
        }
    }
}

#[tauri::command]
fn set_theme(app: AppHandle, index: i64) -> serde_json::Value {
    let (theme, colors) = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.persisted.theme = sanitize_theme_index(index);
        save_persisted(&app, &inner);
        (inner.persisted.theme, theme_colors(&app, &inner))
    };
    if let Some(window) = app.get_window("main") {
        let _ = window.set_background_color(parse_color(&colors.bg));
    }
    push_state(&app);
    reload_talk_webview(&app);
    serde_json::json!({ "ok": true, "theme": theme, "themeColors": colors })
}

/// Ganti lapis gaya saja; warna (theme) tidak disentuh, dan sebaliknya
/// set_theme tidak menyentuh gaya. Kombinasi tersimpan di dua field.
#[tauri::command]
fn set_theme_style(app: AppHandle, index: i64) -> serde_json::Value {
    let style = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.persisted.theme_style = sanitize_theme_style(index);
        save_persisted(&app, &inner);
        inner.persisted.theme_style
    };
    push_state(&app);
    reload_talk_webview(&app);
    serde_json::json!({ "ok": true, "themeStyle": style })
}

#[tauri::command]
fn set_language(app: AppHandle, language: String) -> serde_json::Value {
    let lang = if language == "en" { "en" } else { "id" }.to_string();
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.persisted.language = lang.clone();
        save_persisted(&inner);
    }
    push_state(&app);
    reload_talk_webview(&app);
    serde_json::json!({ "ok": true, "language": lang })
}

/// Simpan config Bywan Talk dari Pengaturan. anon_key kosong/null =
/// key tersimpan dipertahankan (shell tidak pernah menerima key
/// mentah, jadi form tidak bisa mengirim balik yang lama);
/// clear_anon_key menghapusnya. Sesudah simpan, tab Talk yang sudah
/// hidup dimuat ulang sekali dengan fragment config baru; yang belum
/// hidup menerimanya saat webview dibuat.
#[tauri::command]
fn set_talk_config(
    app: AppHandle,
    url: String,
    anon_key: Option<String>,
    clear_anon_key: bool,
) -> serde_json::Value {
    let launch = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        let key = if clear_anon_key {
            String::new()
        } else {
            match anon_key.as_deref().map(str::trim) {
                Some(k) if !k.is_empty() => k.to_string(),
                _ => inner.persisted.talk_anon_key.clone(),
            }
        };
        if key.is_empty() && !clear_anon_key {
            // Belum ada key: simpan URL saja, Talk menampilkan form
            // setup-nya sampai key diisi.
            let clean_url = url.trim().trim_end_matches('/').to_string();
            if validate_talk_config(&clean_url, "sb_publishable_placeholder").is_err() {
                return serde_json::json!({
                    "ok": false,
                    "error": "Project URL harus bentuk https://xxxx.supabase.co",
                });
            }
            inner.persisted.talk_url = clean_url;
        } else if clear_anon_key {
            inner.persisted.talk_url = url.trim().trim_end_matches('/').to_string();
            inner.persisted.talk_anon_key = String::new();
        } else {
            match validate_talk_config(&url, &key) {
                Ok((clean_url, clean_key)) => {
                    inner.persisted.talk_url = clean_url;
                    inner.persisted.talk_anon_key = clean_key;
                }
                Err(error) => return serde_json::json!({ "ok": false, "error": error }),
            }
        }
        save_persisted(&app, &inner);
        talk_launch_url(
            &inner.persisted.talk_url,
            &inner.persisted.talk_anon_key,
            inner.persisted.theme_style,
            inner.persisted.theme,
            &inner.persisted.language,
            &talk_avatars(&inner),
        )
    };
    if let Some(webview) = app.get_webview(&agent_label(TALK_ID)) {
        if let Ok(parsed) = launch.parse::<url::Url>() {
            let _ = webview.navigate(parsed);
        }
    }
    push_state(&app);
    serde_json::json!({ "ok": true })
}

fn parse_color(hex: &str) -> Option<tauri::window::Color> {
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).ok()?;
    Some(tauri::window::Color(
        ((value >> 16) & 0xff) as u8,
        ((value >> 8) & 0xff) as u8,
        (value & 0xff) as u8,
        255,
    ))
}

#[tauri::command]
fn open_download(app: AppHandle, id: String, target: String) -> serde_json::Value {
    let record = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        inner.downloads.get(&id).cloned()
    };
    let Some(record) = record else {
        return serde_json::json!({ "ok": false });
    };
    if target == "file" && record.state == "completed" {
        open_path_external(&record.path);
    } else {
        reveal_in_folder(&record.path);
    }
    hide_popout(&app);
    serde_json::json!({ "ok": true })
}

/// Tutup pop-out (tombol \u{d7}). Untuk unduhan, id-nya diingat
/// supaya polling/selesai tidak memunculkannya lagi.
#[tauri::command]
fn dismiss_popout(app: AppHandle, download_id: Option<String>) -> serde_json::Value {
    if let Some(id) = download_id.filter(|id| !id.is_empty()) {
        let state = app.state::<AppState>();
        lock(&state).dismissed_downloads.insert(id);
    }
    hide_popout(&app);
    serde_json::json!({ "ok": true })
}

// --- Update -------------------------------------------------------------

fn fetch_manifest() -> Result<Manifest, String> {
    let mut response = ureq::get(MANIFEST_URL)
        .header("accept", "application/json")
        .call()
        .map_err(|_| "Belum bisa cek update. Server update belum terjangkau.".to_string())?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|_| "Belum bisa cek update. Manifest update tidak terbaca.".to_string())?;
    let data: serde_json::Value = serde_json::from_str(&text)
        .map_err(|_| "Belum bisa cek update. Manifest update tidak terbaca.".to_string())?;
    parse_manifest(&data)
        .ok_or_else(|| "Belum bisa cek update. Manifest update tidak valid.".to_string())
}

#[tauri::command]
async fn check_update() -> serde_json::Value {
    // ureq sinkron: jangan blokir thread runtime/UI.
    let fetched = tauri::async_runtime::spawn_blocking(fetch_manifest).await;
    match fetched.unwrap_or_else(|_| Err("Belum bisa cek update.".into())) {
        Ok(manifest) => {
            let available = compare_versions(&manifest.version, VERSION)
                .map(|c| c > 0)
                .unwrap_or(false);
            serde_json::json!({
                "ok": true,
                "status": if available { "available" } else { "latest" },
                "manifest": manifest,
            })
        }
        Err(error) => serde_json::json!({ "ok": false, "status": "error", "error": error }),
    }
}

#[tauri::command]
async fn apply_update(app: AppHandle) -> serde_json::Value {
    // Manifest dicek ulang di sini supaya renderer tidak bisa menyuntik
    // alamat unduhan sendiri. Installer NSIS dijalankan silent /S ke
    // folder Programs yang sama (hook nsis-hooks.nsh), app keluar,
    // installer menimpa dan menjalankan app lagi.
    let manifest = match tauri::async_runtime::spawn_blocking(fetch_manifest).await {
        Ok(Ok(m)) => m,
        Ok(Err(error)) => return serde_json::json!({ "ok": false, "error": error }),
        Err(_) => return serde_json::json!({ "ok": false, "error": "Belum bisa cek update." }),
    };
    if compare_versions(&manifest.version, VERSION)
        .map(|c| c <= 0)
        .unwrap_or(true)
    {
        return serde_json::json!({
            "ok": false,
            "error": "Sudah versi terbaru, tidak ada yang perlu diupdate.",
        });
    }
    let download_url = manifest.download_url.clone();
    let bytes = match tauri::async_runtime::spawn_blocking(move || {
        ureq::get(&download_url)
            .call()
            .and_then(|mut r| r.body_mut().read_to_vec().map_err(ureq::Error::from))
    })
    .await
    .unwrap_or_else(|_| Err(ureq::Error::Timeout(ureq::Timeout::Global)))
    {
        Ok(b) => b,
        Err(_) => {
            return serde_json::json!({
                "ok": false,
                "error": "Unduhan update gagal. Server tidak terjangkau.",
            })
        }
    };
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if digest != manifest.sha256 {
        return serde_json::json!({
            "ok": false,
            "error": "File update tidak cocok dengan sha256 manifest. Update dibatalkan, versi lama tetap jalan.",
        });
    }
    if !cfg!(windows) {
        return serde_json::json!({
            "ok": false, "verified": true,
            "error": format!("Update v{} terunduh dan sha256-nya cocok, tapi pemasangan otomatis hanya jalan di Windows. Versi lama tetap jalan.", manifest.version),
        });
    }
    let installer_path = app
        .path()
        .temp_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(format!("BywanAgent-Setup-{}.exe", manifest.version));
    if std::fs::write(&installer_path, &bytes).is_err() {
        return serde_json::json!({
            "ok": false,
            "error": "File update tidak bisa ditulis ke folder sementara. Versi lama tetap jalan.",
        });
    }
    match std::process::Command::new(&installer_path)
        .arg(SILENT_ARG)
        .spawn()
    {
        Ok(_) => {
            let version = manifest.version.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                std::process::exit(0);
            });
            serde_json::json!({
                "ok": true,
                "message": format!("Update v{version} dipasang lewat installer. App akan tertutup dan terbuka lagi sendiri."),
            })
        }
        Err(_) => serde_json::json!({
            "ok": false,
            "error": "Installer update tidak bisa dijalankan. Versi lama tetap jalan.",
        }),
    }
}

// --- Jendela ------------------------------------------------------------

fn create_windows(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let screenshot_popout = screenshot_popout_requested();
    let persisted = load_persisted(app);
    let bounds = persisted.bounds.unwrap_or(Bounds {
        x: 80,
        y: 60,
        width: 1280,
        height: 820,
    });
    let theme = resolve_theme(persisted.theme, true);
    {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        inner.persisted = persisted;
    }

    let main = tauri::WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Bywan Agent")
        .inner_size(bounds.width as f64, bounds.height as f64)
        .position(bounds.x as f64, bounds.y as f64)
        .min_inner_size(720.0, 520.0)
        .background_color(parse_color(&theme.bg).unwrap_or(tauri::window::Color(0, 0, 0, 255)))
        .build()?;
    let maximized = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        inner.persisted.maximized
    };
    if maximized {
        let _ = main.maximize();
    }

    // Tombol melayang: hanya tanda ikon (tanpa kotak), transparan,
    // selalu di atas. Latar alfa 0 supaya sudut tidak pernah kotak.
    tauri::WebviewWindowBuilder::new(app, "button", WebviewUrl::App("button.html".into()))
        .parent(&main)?
        .title("Bywan Agent")
        .inner_size(49.0, 49.0)
        .decorations(false)
        .transparent(true)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .shadow(false)
        .visible(false)
        .build()?;

    // Overlay daftar agent/Pengaturan melayang di atas halaman.
    // TRANSPARAN lagi (v4.1.0): hang lama akar masalahnya deadlock
    // mutex (sudah diperbaiki, lihat on_page_load), bukan transparansi.
    // Panel CSS yang menggambar latar + radius + clip, jadi gaya
    // membulat tidak menyisakan sudut kotak; gaya Bywan radius 0
    // memang tajam. Webview agent tetap lazy.
    tauri::WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .parent(&main)?
        // Judul khusus hanya mode screenshot CI: jendela overlay tidak
        // berdekorasi/skip-taskbar, jadi judul ini tidak tampil ke
        // pengguna, tapi CI bisa menemukan HWND pop-out secara pasti
        // di antara jendela lain yang judulnya sama.
        .title(if screenshot_popout {
            SCREENSHOT_POPOUT_TITLE
        } else {
            "Bywan Agent"
        })
        .inner_size(360.0, 704.0)
        .decorations(false)
        .transparent(true)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .shadow(false)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()?;

    // Pop-out notifikasi di dekat tombol, tidak mengambil fokus.
    tauri::WebviewWindowBuilder::new(app, "popout", WebviewUrl::App("popout.html".into()))
        .parent(&main)?
        .title("Bywan Agent")
        .inner_size(380.0, 96.0)
        .decorations(false)
        .transparent(true)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .shadow(false)
        .visible(false)
        .build()?;

    let active = {
        let state = app.state::<AppState>();
        let inner = lock(&state);
        find_account(&inner, &inner.persisted.active_id.clone())
            .unwrap_or_else(|| accounts(&inner)[0].clone())
    };
    // JANGAN buat child webview agent di dalam setup(): event loop
    // belum jalan, pembuatan WebView2 bisa menunggu message loop dan
    // membekukan jendela sejak start. Antrikan ke main thread sesudah
    // setup selesai; hanya agent aktif yang dibuat (lazy).
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = ensure_agent_webview(&handle, &active);
        layout_agent_webviews(&handle);
        position_button(&handle);
        if let Some(button) = handle.get_webview_window("button") {
            let _ = button.show();
        }
        push_state(&handle);
    })?;
    if screenshot_popout {
        // Beri overlay waktu memuat JS/state dulu, lalu buka lewat
        // jalur yang sama persis dengan klik tombol melayang.
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(2500));
            let popout_handle = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                open_overlay_inner(&popout_handle, "agents");
            });
        });
    }
    Ok(())
}

fn remember_bounds(app: &AppHandle) {
    let Some(window) = app.get_window("main") else {
        return;
    };
    let maximized = window.is_maximized().unwrap_or(false);
    let bounds = if maximized {
        None
    } else if let (Ok(pos), Ok(size)) = (window.outer_position(), window.inner_size()) {
        let scale = window.scale_factor().unwrap_or(1.0);
        Some(Bounds {
            x: (pos.x as f64 / scale) as i32,
            y: (pos.y as f64 / scale) as i32,
            width: (size.width as f64 / scale) as u32,
            height: (size.height as f64 / scale) as u32,
        })
    } else {
        None
    };
    // Resized/Moved beruntun saat drag: tulis file maks 2x/detik,
    // dan tidak pernah I/O selagi lock dipegang.
    let snapshot = {
        let state = app.state::<AppState>();
        let mut inner = lock(&state);
        if inner
            .last_bounds_save
            .is_some_and(|at| at.elapsed() < Duration::from_millis(500))
        {
            return;
        }
        inner.last_bounds_save = Some(Instant::now());
        inner.persisted.maximized = maximized;
        if bounds.is_some() {
            inner.persisted.bounds = bounds;
        }
        inner.persisted.clone()
    };
    save_persisted_data(app, &snapshot);
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .manage(AppState(Mutex::new(Inner {
            persisted: Persisted::default(),
            overlay_kind: None,
            last_blur_close: None,
            popout_account: None,
            popout_until: None,
            last_signal: HashMap::new(),
            last_system_account: None,
            downloads: HashMap::new(),
            dismissed_downloads: HashSet::new(),
            download_seq: 0,
            popup_seq: 0,
            main_thread_id: None,
            last_bounds_save: None,
            history: HashMap::new(),
            loading: HashMap::new(),
            avatar_chunks: HashMap::new(),
            avatar_fetch_at: HashMap::new(),
            last_used: HashMap::new(),
            minimized_since: None,
            page_bg_lum: HashMap::new(),
            #[cfg(windows)]
            environments: HashMap::new(),
        })))
        .invoke_handler(tauri::generate_handler![
            get_state,
            switch_account,
            add_custom_account,
            update_custom_account,
            rename_account,
            set_account_avatar,
            delete_custom_account,
            nav,
            open_external,
            toggle_overlay,
            close_overlay,
            move_button,
            set_notifications,
            set_memory_saver,
            set_open_links_external,
            close_agent,
            set_theme,
            set_theme_style,
            set_language,
            set_talk_config,
            open_download,
            dismiss_popout,
            check_update,
            apply_update,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            {
                let state = handle.state::<AppState>();
                lock(&state).main_thread_id = Some(std::thread::current().id());
            }
            // Klik toast Windows membuka agent terakhir yang memberi
            // notifikasi (hanya selagi toast tampil, batas plugin).
            let click_handle = handle.clone();
            let _ = handle.notification().on_action(move |_action| {
                let account_id = {
                    let state = click_handle.state::<AppState>();
                    let inner = lock(&state);
                    inner.last_system_account.clone()
                };
                if let Some(window) = click_handle.get_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
                if let Some(id) = account_id {
                    let _ = switch_account_inner(&click_handle, &id);
                }
            });
            create_windows(&handle)?;
            // Hemat memori: periksa tiap 15 detik, tutup renderer
            // agent idle (grace 90 detik, satu renderer aktif).
            let sweep_handle = handle.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(15));
                let h = sweep_handle.clone();
                let _ = sweep_handle.run_on_main_thread(move || memory_saver_sweep(&h));
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            let app = window.app_handle().clone();
            match (window.label(), event) {
                ("main", WindowEvent::Resized(_)) | ("main", WindowEvent::Moved(_)) => {
                    remember_bounds(&app);
                    layout_agent_webviews(&app);
                    position_button(&app);
                    position_popout(&app);
                    let overlay_open = {
                        let state = app.state::<AppState>();
                        let inner = lock(&state);
                        inner.overlay_kind.is_some()
                    };
                    if overlay_open {
                        position_overlay(&app);
                    }
                    if main_minimized(&app) {
                        {
                            let state = app.state::<AppState>();
                            let mut inner = lock(&state);
                            if inner.minimized_since.is_none() {
                                inner.minimized_since = Some(Instant::now());
                            }
                        }
                        close_overlay_inner(&app);
                        hide_popout(&app);
                        if let Some(button) = app.get_webview_window("button") {
                            let _ = button.hide();
                        }
                    } else {
                        {
                            let state = app.state::<AppState>();
                            lock(&state).minimized_since = None;
                        }
                        // Renderer aktif mungkin di-unload saat
                        // minimized lama: buat lagi (sesi + URL
                        // terakhir pulih), tetap satu renderer.
                        let active = {
                            let state = app.state::<AppState>();
                            let inner = lock(&state);
                            find_account(&inner, &inner.persisted.active_id.clone())
                        };
                        if let Some(active) = active {
                            if app.get_webview(&agent_label(&active.id)).is_none() {
                                let _ = ensure_agent_webview(&app, &active);
                                layout_agent_webviews(&app);
                            }
                        }
                        if let Some(button) = app.get_webview_window("button") {
                            let _ = button.show();
                        }
                    }
                }
                ("main", WindowEvent::Focused(true)) => {
                    let state = app.state::<AppState>();
                    let mut inner = lock(&state);
                    let active = inner.persisted.active_id.clone();
                    inner.persisted.unread.retain(|u| u != &active);
                    save_persisted(&app, &inner);
                    drop(inner);
                    push_state(&app);
                }
                ("main", WindowEvent::CloseRequested { .. }) => {
                    remember_bounds(&app);
                }
                ("overlay", WindowEvent::Focused(false)) => {
                    let kind = {
                        let state = app.state::<AppState>();
                        let mut inner = lock(&state);
                        let kind = inner.overlay_kind.clone();
                        if let Some(k) = &kind {
                            inner.last_blur_close = Some((k.clone(), Instant::now()));
                        }
                        kind
                    };
                    if kind.is_some() {
                        close_overlay_inner(&app);
                    }
                }
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("Bywan Agent gagal jalan");
}
