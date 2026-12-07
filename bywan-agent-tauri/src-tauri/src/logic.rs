//! Logika murni Bywan Agent (tanpa Tauri/DOM), port dari modul Electron
//! accounts/custom/themes/notify/downloads/update/layout supaya aturan
//! yang sama diuji di sini.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const VERSION: &str = "4.4.0";
/// Agent tidak aktif lebih lama dari ini ditutup mesinnya (hemat memori).
pub const MEMORY_SAVER_IDLE_SECS: u64 = 300;
pub const UPDATE_MANIFEST_URL: &str = "https://bywan.my.id/bywan-agent/update.json";
/// Folder install yang sama dengan installer Electron, dipaksa hook NSIS.
pub const INSTALL_DIR_SUFFIX: &str = "Programs\\Bywan Agent";
pub const EXE_NAME: &str = "Bywan Agent.exe";
/// Argumen silent yang dipakai updater Electron sekarang dan updater Tauri.
pub const SILENT_ARG: &str = "/S";

/// Keputusan popup/navigasi berdasarkan skema URL.
/// - InApp: http/https/about/blob dibuka di popup dalam app dengan
///   sesi agent yang sama. `about:blank` WAJIB in-app: halaman
///   koneksi/OAuth membuka about:blank lalu mengarahkannya sendiri;
///   melemparnya ke OS memicu dialog Windows "Get an app to open
///   this 'about' link" dan halaman melapor pop-up diblokir.
/// - External: hanya skema yang memang disengaja pengguna
///   (mailto/tel/sms) yang boleh ke aplikasi luar.
/// - Deny: skema lain ditolak diam-diam, tidak pernah ke OS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlAction {
    InApp,
    External,
    Deny,
}

pub fn url_action(scheme: &str) -> UrlAction {
    match scheme {
        "http" | "https" | "about" | "blob" => UrlAction::InApp,
        "mailto" | "tel" | "sms" => UrlAction::External,
        _ => UrlAction::Deny,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub role: String,
    /// Subjudul pendek baris daftar; peran penuh tetap di `role`.
    pub short_role: String,
    pub url: String,
    /// Folder data WebView2 per agent (relatif folder profiles).
    pub profile: String,
    /// Layanan untuk ikon merek (muse/claude/chatgpt/gemini/whatsapp/
    /// crosswalk/perplexity/grok/grup/custom), bebas dari nama tampil
    /// supaya rename tidak mengganti ikon.
    pub service: String,
    #[serde(default)]
    pub custom: bool,
}

fn account(
    id: &str,
    name: &str,
    role: &str,
    short_role: &str,
    url: &str,
    profile: &str,
    service: &str,
) -> Account {
    Account {
        id: id.into(),
        name: name.into(),
        role: role.into(),
        short_role: short_role.into(),
        url: url.into(),
        profile: profile.into(),
        service: service.into(),
        custom: false,
    }
}

/// Roster bawaan instalasi baru (generik): satu Muse + Crosswalk.
/// Layanan lain ditambah sendiri lewat tombol + (preset).
pub fn fresh_builtin_accounts() -> Vec<Account> {
    vec![
        account(
            "muse",
            "Muse",
            "muse.ai",
            "muse.ai",
            "https://muse.ai",
            "muse",
            "muse",
        ),
        account(
            "crosswalk",
            "Crosswalk",
            "crosswalk.to",
            "crosswalk.to",
            "https://crosswalk.to/me",
            "crosswalk",
            "crosswalk",
        ),
    ]
}

/// Roster bawaan pengguna lama (state file sudah ada sebelum v4.1.0):
/// dipertahankan persis — id, nama, peran, URL, dan folder sesi tidak
/// disentuh migrasi. Grup+Wanna berbagi profil "wanna" seperti semula.
pub fn legacy_builtin_accounts() -> Vec<Account> {
    vec![
        account(
            "grup",
            "Grup",
            "Panel grup agent",
            "Semua agent",
            "https://muse.ai/library/artifacts/agent-group-chat-bd2a89391db54301ab96b480cb4f73ab",
            "wanna",
            "grup",
        ),
        account(
            "wanna",
            "Wanna",
            "Muse, desain",
            "Desain",
            "https://muse.ai",
            "wanna",
            "muse",
        ),
        account(
            "allfaa",
            "ALLFAA",
            "Muse, konten",
            "Konten",
            "https://muse.ai",
            "allfaa",
            "muse",
        ),
        account(
            "claude",
            "Claude",
            "Riset, penulisan, review",
            "Riset & review",
            "https://claude.ai",
            "claude",
            "claude",
        ),
        account(
            "chatgpt",
            "ChatGPT",
            "Teknis, coding, QA",
            "Teknis & QA",
            "https://chatgpt.com",
            "chatgpt",
            "chatgpt",
        ),
        account(
            "crosswalk",
            "Crosswalk",
            "Ruang bywanbridge",
            "Bridge tugas",
            "https://crosswalk.to/me#cw=bywanbridge",
            "crosswalk",
            "crosswalk",
        ),
        account(
            "gemini",
            "Gemini",
            "Google Gemini, riset & multimodal",
            "Riset multimodal",
            "https://gemini.google.com",
            "gemini",
            "gemini",
        ),
        account(
            "whatsapp",
            "WhatsApp",
            "Chat WhatsApp Web",
            "Chat",
            "https://web.whatsapp.com",
            "whatsapp",
            "whatsapp",
        ),
    ]
}

pub fn fresh_builtin_ids() -> Vec<String> {
    fresh_builtin_accounts().into_iter().map(|a| a.id).collect()
}

pub fn legacy_builtin_ids() -> Vec<String> {
    legacy_builtin_accounts()
        .into_iter()
        .map(|a| a.id)
        .collect()
}

/// Semua id bawaan yang pernah ada; id custom tidak boleh menabraknya.
pub fn known_builtin_ids() -> Vec<String> {
    let mut ids = legacy_builtin_ids();
    for id in fresh_builtin_ids() {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// Bersihkan daftar id bawaan tersimpan: hanya id dikenal, tanpa
/// duplikat, urutan tersimpan dipertahankan. Kosong -> roster sesuai
/// bendera legacy (instalasi baru tidak pernah legacy).
pub fn sanitize_builtin_ids(value: &[String], legacy: bool) -> Vec<String> {
    let known = known_builtin_ids();
    let mut out: Vec<String> = Vec::new();
    for id in value {
        if known.contains(id) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    if out.is_empty() {
        if legacy {
            legacy_builtin_ids()
        } else {
            fresh_builtin_ids()
        }
    } else {
        out
    }
}

/// Agent bawaan untuk roster tersimpan. Varian Crosswalk mengikuti
/// bendera legacy: pengguna lama tetap membuka ruangnya, instalasi
/// baru membuka Crosswalk generik. Nama hasil rename diterapkan di
/// sini; id/profil/URL tidak pernah berubah oleh rename.
pub fn builtin_accounts_for(
    ids: &[String],
    legacy: bool,
    names: &std::collections::HashMap<String, String>,
) -> Vec<Account> {
    let catalog = if legacy {
        legacy_builtin_accounts()
    } else {
        fresh_builtin_accounts()
    };
    ids.iter()
        .filter_map(|id| {
            // Id legacy yang muncul di roster non-legacy (mis. state
            // hasil suntingan tangan) tetap dikenali dari katalog lama
            // supaya sesinya tidak hilang; sebaliknya id "muse" di
            // roster legacy dikenali dari katalog baru.
            let mut found = catalog.iter().find(|a| &a.id == id).cloned().or_else(|| {
                legacy_builtin_accounts()
                    .into_iter()
                    .chain(fresh_builtin_accounts())
                    .find(|a| &a.id == id)
            })?;
            if let Some(name) = names.get(id) {
                if let Ok(clean) = validate_name(name) {
                    found.name = clean;
                }
            }
            Some(found)
        })
        .collect()
}

/// Nama tampil hasil rename yang valid saja, untuk id di roster.
pub fn sanitize_account_names(
    value: &std::collections::HashMap<String, String>,
    valid_ids: &[String],
) -> std::collections::HashMap<String, String> {
    value
        .iter()
        .filter(|(id, _)| valid_ids.contains(id))
        .filter_map(|(id, name)| validate_name(name).ok().map(|clean| (id.clone(), clean)))
        .collect()
}

// --- Avatar agent -------------------------------------------------------

/// Batas panjang data URL avatar. UI mengecilkan gambar jadi persegi
/// maks 256px (WebP/JPEG) sebelum kirim, jadi hasil normal jauh di
/// bawah batas ini; batasnya menjaga state.json tidak membengkak
/// oleh kiriman di luar jalur UI.
pub const MAX_AVATAR_DATA_URL_LEN: usize = 512 * 1024;

/// Avatar tersimpan hanya data URL gambar raster base64
/// (png/jpeg/webp). SVG ditolak: bisa membawa script. Selain itu
/// ditolak supaya state tidak jadi tempat titip muatan sembarang.
pub fn validate_avatar_data_url(value: &str) -> Result<String, String> {
    let clean = value.trim();
    if clean.len() > MAX_AVATAR_DATA_URL_LEN {
        return Err("Gambar avatar terlalu besar.".into());
    }
    let payload = [
        "data:image/png;base64,",
        "data:image/jpeg;base64,",
        "data:image/webp;base64,",
    ]
    .iter()
    .find_map(|prefix| clean.strip_prefix(prefix))
    .ok_or_else(|| "Avatar harus gambar PNG, JPEG, atau WebP.".to_string())?;
    if payload.is_empty()
        || !payload
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
    {
        return Err("Data gambar avatar tidak terbaca.".into());
    }
    Ok(clean.to_string())
}

/// Avatar valid saja, untuk id yang masih ada di roster. State lama
/// tanpa field avatar menghasilkan map kosong (ikon merek tampil).
pub fn sanitize_account_avatars(
    value: &std::collections::HashMap<String, String>,
    valid_ids: &[String],
) -> std::collections::HashMap<String, String> {
    value
        .iter()
        .filter(|(id, _)| valid_ids.contains(id))
        .filter_map(|(id, avatar)| {
            validate_avatar_data_url(avatar)
                .ok()
                .map(|clean| (id.clone(), clean))
        })
        .collect()
}

// --- Agent custom -------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CustomRecord {
    pub id: String,
    pub name: String,
    pub url: String,
    /// Preset layanan saat ditambah (untuk ikon merek); state lama
    /// tanpa field ini ditebak dari host URL saat dibaca.
    #[serde(default)]
    pub service: String,
}

pub const MAX_CUSTOM_ACCOUNTS: usize = 30;
pub const MAX_NAME_LENGTH: usize = 40;

pub fn presets() -> Vec<serde_json::Value> {
    [
        ("muse", "Muse", "https://muse.ai"),
        ("claude", "Claude", "https://claude.ai"),
        ("chatgpt", "ChatGPT", "https://chatgpt.com"),
        ("gemini", "Gemini", "https://gemini.google.com"),
        ("whatsapp", "WhatsApp", "https://web.whatsapp.com"),
        ("crosswalk", "Crosswalk", "https://crosswalk.to/me"),
        ("perplexity", "Perplexity", "https://www.perplexity.ai"),
        ("grok", "Grok", "https://grok.com"),
        ("custom", "Custom URL", ""),
    ]
    .into_iter()
    .map(|(id, label, url)| {
        serde_json::json!({
            "id": id, "label": label, "url": url,
        })
    })
    .collect()
}

pub fn is_custom_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("custom-") else {
        return false;
    };
    (6..=32).contains(&rest.len())
        && rest
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

pub fn generate_custom_id(existing: &[String], seed: u64) -> String {
    // Id acak dari seed waktu+counter pemanggil; bukan dari nama, jadi
    // edit nama/URL tidak mengganti folder sesi.
    let mut x = seed ^ 0x9e3779b97f4a7c15;
    for _ in 0..50 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let id = format!("custom-{x:012x}");
        if !existing.iter().any(|e| e == &id) {
            return id;
        }
    }
    format!("custom-{seed:012x}")
}

/// Nama tampil agent (dipakai tambah/edit custom dan rename bawaan).
pub fn validate_name(name: &str) -> Result<String, String> {
    let clean_name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean_name.is_empty() {
        return Err("Nama agent belum diisi.".into());
    }
    if clean_name.chars().count() > MAX_NAME_LENGTH {
        return Err(format!("Nama agent maksimal {MAX_NAME_LENGTH} karakter."));
    }
    Ok(clean_name)
}

pub fn validate_custom_input(name: &str, url: &str) -> Result<(String, String), String> {
    let clean_name = validate_name(name)?;
    let raw = url.trim();
    if raw.is_empty() {
        return Err("URL agent belum diisi.".into());
    }
    if raw.chars().any(|c| c.is_whitespace()) {
        return Err("URL tidak boleh mengandung spasi.".into());
    }
    let with_scheme = if has_scheme(raw) {
        raw.to_string()
    } else {
        format!("https://{raw}")
    };
    let parsed = url::Url::parse(&with_scheme)
        .map_err(|_| "URL tidak terbaca. Contoh: https://claude.ai".to_string())?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("URL harus diawali https:// atau http://".into());
    }
    match parsed.host_str() {
        Some(h) if h == "localhost" || h.contains('.') => {}
        _ => return Err("URL belum lengkap. Contoh: https://claude.ai".into()),
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL tidak boleh berisi username/password.".into());
    }
    Ok((clean_name, parsed.to_string()))
}

fn has_scheme(raw: &str) -> bool {
    let Some((scheme, _)) = raw.split_once(':') else {
        return false;
    };
    !scheme.is_empty()
        && scheme
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
}

/// Id layanan preset yang dikenal; selain itu "custom".
pub fn sanitize_service(value: &str) -> String {
    match value {
        "muse" | "claude" | "chatgpt" | "gemini" | "whatsapp" | "crosswalk" | "perplexity"
        | "grok" => value.to_string(),
        _ => "custom".into(),
    }
}

/// Tebak layanan dari host URL (state lama / custom URL layanan dikenal).
pub fn service_for_url(url: &str) -> String {
    let host = url::Url::parse(url)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.trim_start_matches("www.").to_string())
        })
        .unwrap_or_default();
    match host.as_str() {
        "muse.ai" => "muse",
        "claude.ai" => "claude",
        "chatgpt.com" | "chat.openai.com" => "chatgpt",
        "gemini.google.com" => "gemini",
        "web.whatsapp.com" => "whatsapp",
        "crosswalk.to" => "crosswalk",
        "perplexity.ai" => "perplexity",
        "grok.com" => "grok",
        _ => "custom",
    }
    .into()
}

pub fn sanitize_custom_accounts(value: &[CustomRecord]) -> Vec<CustomRecord> {
    let builtin = known_builtin_ids();
    let mut seen: Vec<String> = Vec::new();
    let mut clean = Vec::new();
    for record in value {
        if clean.len() >= MAX_CUSTOM_ACCOUNTS {
            break;
        }
        if !is_custom_id(&record.id) || builtin.contains(&record.id) || seen.contains(&record.id) {
            continue;
        }
        let Ok((name, url)) = validate_custom_input(&record.name, &record.url) else {
            continue;
        };
        seen.push(record.id.clone());
        let service = sanitize_service(&record.service);
        clean.push(CustomRecord {
            id: record.id.clone(),
            name,
            url: url.clone(),
            service: if service == "custom" {
                service_for_url(&url)
            } else {
                service
            },
        });
    }
    clean
}

/// Roster tampil: bawaan sesuai state (baru: Muse+Crosswalk; lama:
/// roster lamanya persis) lalu agent custom. Nama rename bawaan dari
/// `names`; sesi/profil tidak disentuh.
pub fn merge_accounts(
    builtin_ids: &[String],
    legacy: bool,
    names: &std::collections::HashMap<String, String>,
    custom: &[CustomRecord],
) -> Vec<Account> {
    let mut accounts = builtin_accounts_for(builtin_ids, legacy, names);
    for record in sanitize_custom_accounts(custom) {
        let host = url::Url::parse(&record.url)
            .ok()
            .and_then(|u| {
                u.host_str()
                    .map(|h| h.trim_start_matches("www.").to_string())
            })
            .unwrap_or_else(|| record.url.clone());
        accounts.push(Account {
            profile: record.id.clone(),
            id: record.id,
            name: record.name,
            role: host.clone(),
            short_role: host,
            url: record.url,
            service: record.service,
            custom: true,
        });
    }
    accounts
}

pub fn shortcut_hint(count: usize) -> String {
    let last = count.min(9);
    let mut hint = format!("Ctrl+1 sampai {last} pindah tab, Ctrl+, Pengaturan.");
    if count > 9 {
        hint += " Agent ke-10 dan seterusnya dibuka dari daftar ini, Ctrl+angka hanya sampai 9.";
    }
    hint += " Login tiap tab sekali, sesi tersimpan di laptop ini.";
    hint
}

// --- Tema ---------------------------------------------------------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub bg: &'static str,
    pub accent: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub surface: &'static str,
    #[serde(rename = "onAccent")]
    pub on_accent: &'static str,
    #[serde(skip)]
    pub system: bool,
}

pub const THEMES: &[Theme] = &[
    Theme {
        name: "Hitam Merah Bywan",
        bg: "#000000",
        accent: "#e61b1b",
        text: "#ffffff",
        muted: "#a8a8a8",
        surface: "#141414",
        on_accent: "#ffffff",
        system: false,
    },
    Theme {
        name: "Putih",
        bg: "#ffffff",
        accent: "#e61b1b",
        text: "#111111",
        muted: "#666666",
        surface: "#f0f0f0",
        on_accent: "#ffffff",
        system: false,
    },
    Theme {
        name: "Kertas krem",
        bg: "#f5efe0",
        accent: "#c0392b",
        text: "#2b2118",
        muted: "#7a6a58",
        surface: "#ede3d0",
        on_accent: "#ffffff",
        system: false,
    },
    Theme {
        name: "Samudra biru",
        bg: "#06283d",
        accent: "#29b6f6",
        text: "#ffffff",
        muted: "#9cc4d8",
        surface: "#0b3a56",
        on_accent: "#06283d",
        system: false,
    },
    Theme {
        name: "Hutan hijau",
        bg: "#0e2417",
        accent: "#43a047",
        text: "#ffffff",
        muted: "#a5c4ae",
        surface: "#173a26",
        on_accent: "#ffffff",
        system: false,
    },
    Theme {
        name: "Unggu",
        bg: "#1e1033",
        accent: "#9c4dff",
        text: "#ffffff",
        muted: "#c3aee0",
        surface: "#2c1a4a",
        on_accent: "#ffffff",
        system: false,
    },
    Theme {
        name: "Pink",
        bg: "#2b0f1e",
        accent: "#ff5c9e",
        text: "#ffffff",
        muted: "#e0aec4",
        surface: "#3d1830",
        on_accent: "#2b0f1e",
        system: false,
    },
    Theme {
        name: "Kuning",
        bg: "#fff8e1",
        accent: "#f9a825",
        text: "#2b2118",
        muted: "#8a7a5a",
        surface: "#fff0c2",
        on_accent: "#2b2118",
        system: false,
    },
    Theme {
        name: "Abu",
        bg: "#1c1c1e",
        accent: "#9e9e9e",
        text: "#ffffff",
        muted: "#b0b0b0",
        surface: "#2c2c2e",
        on_accent: "#111111",
        system: false,
    },
    Theme {
        name: "Ikuti sistem",
        bg: "#000000",
        accent: "#e61b1b",
        text: "#ffffff",
        muted: "#a8a8a8",
        surface: "#141414",
        on_accent: "#ffffff",
        system: true,
    },
];

/// Lapis gaya tema: bentuk panel/sudut/blur/huruf, terpisah dari lapis
/// warna (THEMES). Kombinasi gaya x warna bebas; ganti satu lapis tidak
/// mereset lapis lain karena keduanya field persisten terpisah.
pub const THEME_STYLES: [&str; 4] = ["Bywan", "Rounded", "Liquid Glass", "Android Modern"];

pub fn sanitize_theme_style(value: i64) -> usize {
    if value >= 0 && (value as usize) < THEME_STYLES.len() {
        value as usize
    } else {
        0
    }
}

pub fn sanitize_theme_index(value: i64) -> usize {
    if value >= 0 && (value as usize) < THEMES.len() {
        value as usize
    } else {
        0
    }
}

/// Warna efektif; Ikuti sistem: gelap -> Hitam Merah, terang -> Putih.
pub fn resolve_theme(index: usize, system_dark: bool) -> Theme {
    let i = sanitize_theme_index(index as i64);
    if THEMES[i].system {
        let mut t = THEMES[if system_dark { 0 } else { 1 }].clone();
        t.name = THEMES[i].name;
        t
    } else {
        THEMES[i].clone()
    }
}

// --- Notifikasi ---------------------------------------------------------

pub const SIGNAL_PREFIX: &str = "__BYWAN_NOTIFY__";
pub const SHORTCUT_PREFIX: &str = "__BYWAN_SHORTCUT__";

#[derive(Clone, Debug, PartialEq)]
pub enum Signal {
    Notification { title: String, body: String },
    Badge { count: u32, marked: bool },
    BadgeClear,
    Live,
}

pub fn sanitize_text(value: &str, max: usize) -> String {
    let clean: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() > max {
        let cut: String = clean.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", cut.trim_end())
    } else {
        clean
    }
}

pub fn parse_signal_message(message: &str) -> Option<Signal> {
    let json = message.strip_prefix(SIGNAL_PREFIX)?;
    let raw: serde_json::Value = serde_json::from_str(json).ok()?;
    match raw.get("kind")?.as_str()? {
        "notification" => Some(Signal::Notification {
            title: sanitize_text(raw.get("title")?.as_str().unwrap_or(""), 120),
            body: sanitize_text(raw.get("body").and_then(|v| v.as_str()).unwrap_or(""), 200),
        }),
        "badge" => Some(Signal::Badge {
            count: raw
                .get("count")
                .and_then(|v| v.as_u64())
                .unwrap_or(0)
                .min(9999) as u32,
            marked: raw.get("marked").and_then(|v| v.as_bool()).unwrap_or(false),
        }),
        "badge-clear" => Some(Signal::BadgeClear),
        "live" => Some(Signal::Live),
        _ => None,
    }
}

#[derive(Debug, PartialEq)]
pub struct NotifyDecision {
    pub mark: bool,
    pub popout: bool,
    pub system: bool,
}

pub fn decide_notification(
    enabled: bool,
    account_id: &str,
    active_id: &str,
    app_focused: bool,
    minimized: bool,
) -> NotifyDecision {
    if !enabled {
        return NotifyDecision {
            mark: false,
            popout: false,
            system: false,
        };
    }
    let viewing = account_id == active_id && app_focused && !minimized;
    let mark = !viewing;
    NotifyDecision {
        mark,
        popout: mark && !minimized,
        system: mark && (!app_focused || minimized),
    }
}

pub fn sanitize_unread(value: &[String], valid_ids: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in value {
        if valid_ids.contains(id) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

// --- Unduhan ------------------------------------------------------------

pub fn safe_filename(name: &str) -> String {
    let normalized = name.replace('\\', "/");
    let base = normalized.rsplit('/').next().unwrap_or("").trim();
    // Karakter terlarang Windows dibuang supaya WebView2 tidak gagal simpan.
    let clean: String = base
        .chars()
        .map(|c| {
            if "<>:\"|?*".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_end_matches('.').to_string();
    if clean.is_empty() || clean == "." || clean == ".." {
        "unduhan".into()
    } else {
        clean
    }
}

pub fn unique_save_path(dir: &Path, filename: &str, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let safe = safe_filename(filename);
    let path = Path::new(&safe);
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let stem = safe.strip_suffix(&ext).unwrap_or(&safe).to_string();
    let mut candidate = dir.join(&safe);
    let mut i = 1;
    while exists(&candidate) {
        candidate = dir.join(format!("{stem} ({i}){ext}"));
        i += 1;
    }
    candidate
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let units = ["KB", "MB", "GB"];
    let mut value = bytes as f64 / 1024.0;
    let mut unit = units[0];
    for next in &units[1..] {
        if value < 1024.0 {
            break;
        }
        value /= 1024.0;
        unit = next;
    }
    if value >= 100.0 {
        format!("{} {unit}", value.round() as u64)
    } else {
        format!("{value:.1} {unit}")
    }
}

/// Progres unduhan WebView2: total tidak diberikan Tauri, jadi teksnya
/// byte terunduh dari polling ukuran file tujuan.
pub fn progress_text(received: u64) -> String {
    format!("{} terunduh", format_bytes(received))
}

// --- Update -------------------------------------------------------------

pub fn parse_version(version: &str) -> Option<[u64; 3]> {
    let v = version.trim().strip_prefix('v').unwrap_or(version.trim());
    let parts: Vec<&str> = v.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let mut out = [0u64; 3];
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        out[i] = part.parse().ok()?;
    }
    Some(out)
}

pub fn compare_versions(a: &str, b: &str) -> Option<i32> {
    let (pa, pb) = (parse_version(a)?, parse_version(b)?);
    for i in 0..3 {
        if pa[i] != pb[i] {
            return Some(if pa[i] > pb[i] { 1 } else { -1 });
        }
    }
    Some(0)
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Manifest {
    pub version: String,
    #[serde(rename = "downloadUrl")]
    pub download_url: String,
    pub sha256: String,
    pub notes: String,
}

/// Manifest yang sama dengan updater Electron: installer_url exe NSIS
/// silent /S. zip_url lama tidak diterima di Tauri (installer saja).
pub fn parse_manifest(data: &serde_json::Value) -> Option<Manifest> {
    let version = data.get("version")?.as_str()?;
    parse_version(version)?;
    let download_url = data.get("installer_url")?.as_str()?;
    let https = download_url.starts_with("https://")
        || download_url.starts_with("http://127.0.0.1")
        || download_url.starts_with("http://localhost");
    if !https {
        return None;
    }
    let sha256 = data.get("sha256")?.as_str()?;
    if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(Manifest {
        version: version.trim().trim_start_matches('v').to_string(),
        download_url: download_url.to_string(),
        sha256: sha256.to_lowercase(),
        notes: data
            .get("notes")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

// --- Layout -------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub fn clamp_button_pos(pos: Option<(i32, i32)>, content_w: i32, content_h: i32) -> (i32, i32) {
    let (size, margin) = (49, 12);
    let (x, y) = pos.unwrap_or((margin, margin));
    (
        x.clamp(margin, (content_w - size - margin).max(margin)),
        y.clamp(margin, (content_h - size - margin).max(margin)),
    )
}

pub fn overlay_bounds(content: Rect, kind: &str, anchor: (i32, i32)) -> Rect {
    let margin = 12;
    // Daftar agent dan Pengaturan berbagi jangkar kiri-atas yang sama
    // relatif tombol melayang: pindah agents<->settings tidak melompat
    // (dulu Pengaturan menempel kanan-atas). Lebar/tinggi boleh beda;
    // posisi hanya digeser kalau panelnya keluar jendela (clamp).
    // Tinggi sama untuk kedua panel: clamp bawah pun menghasilkan y
    // yang sama, jadi tidak ada lompatan vertikal sama sekali. Isi
    // keduanya scroll di dalam panel.
    let height = 744.min((content.height - margin * 2).max(240));
    let width = if kind == "settings" {
        460.min((content.width - margin * 2).max(300))
    } else {
        // 360: nama agent + subjudul tidak terpotong seperti popup 300 lama.
        360.min((content.width - margin * 2).max(280))
    };
    let x = (content.x + anchor.0).clamp(
        content.x + margin,
        (content.x + content.width - width - margin).max(content.x + margin),
    );
    let mut y = content.y + anchor.1 + 57;
    if y + height > content.y + content.height - margin {
        y = content.y + content.height - height - margin;
    }
    Rect {
        x,
        y: y.max(content.y + margin),
        width,
        height,
    }
}

pub fn popout_bounds(content: Rect, anchor: (i32, i32)) -> Rect {
    let margin = 12;
    let width = 380.min((content.width - margin * 2).max(260));
    let height = 96;
    let x = (content.x + anchor.0).clamp(
        content.x + margin,
        (content.x + content.width - width - margin).max(content.x + margin),
    );
    let mut y = content.y + anchor.1 + 57;
    if y + height > content.y + content.height - margin {
        y = content.y + anchor.1 - height - 8;
    }
    Rect {
        x,
        y: y.clamp(
            content.y + margin,
            (content.y + content.height - height - margin).max(content.y + margin),
        ),
        width,
        height,
    }
}

/// Pilih agent yang mesinnya boleh ditutup hemat memori: bukan aktif,
/// bukan yang paling baru dipakai sesudah aktif, idle >= batas, dan
/// tidak sedang mengunduh. `idle_secs` = (id, detik sejak terakhir
/// dipakai) hanya untuk agent yang webview-nya sedang hidup.
pub fn memory_saver_candidates(
    active_id: &str,
    idle_secs: &[(String, u64)],
    downloading: &[String],
) -> Vec<String> {
    let recent = idle_secs
        .iter()
        .filter(|(id, _)| id != active_id)
        .min_by_key(|(_, secs)| *secs)
        .map(|(id, _)| id.clone());
    idle_secs
        .iter()
        .filter(|(id, secs)| {
            id != active_id
                && Some(id) != recent.as_ref()
                && *secs >= MEMORY_SAVER_IDLE_SECS
                && !downloading.contains(id)
        })
        .map(|(id, _)| id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_grup_wanna_satu_profil_lainnya_terpisah() {
        let accounts = legacy_builtin_accounts();
        assert_eq!(accounts.len(), 8);
        assert_eq!(accounts[0].profile, accounts[1].profile);
        let mut profiles: Vec<&str> = accounts[1..].iter().map(|a| a.profile.as_str()).collect();
        profiles.sort();
        profiles.dedup();
        assert_eq!(profiles.len(), 7);
        // WhatsApp bawaan: sesi sendiri, bukan berbagi profil lain.
        let wa = accounts.iter().find(|a| a.id == "whatsapp").unwrap();
        assert_eq!(wa.url, "https://web.whatsapp.com");
        assert_eq!(wa.profile, "whatsapp");
        assert!(!wa.custom);
    }

    #[test]
    fn custom_validasi_dan_sanitasi() {
        assert!(validate_custom_input("Muse kedua", "muse.ai").is_ok());
        assert!(validate_custom_input("", "https://x.ai").is_err());
        assert!(validate_custom_input("A", "javascript:alert(1)").is_err());
        assert!(validate_custom_input("A", "https://user:pass@x.ai").is_err());
        let records = vec![
            CustomRecord {
                id: "custom-abc123".into(),
                name: "A".into(),
                url: "https://a.ai".into(),
                service: String::new(),
            },
            CustomRecord {
                id: "wanna".into(),
                name: "B".into(),
                url: "https://b.ai".into(),
                service: String::new(),
            },
            CustomRecord {
                id: "custom-abc123".into(),
                name: "C".into(),
                url: "https://c.ai".into(),
                service: String::new(),
            },
        ];
        assert_eq!(sanitize_custom_accounts(&records).len(), 1);
        let names = std::collections::HashMap::new();
        assert_eq!(
            merge_accounts(&legacy_builtin_ids(), true, &names, &records).len(),
            9
        );
        assert_eq!(
            merge_accounts(&fresh_builtin_ids(), false, &names, &records).len(),
            3
        );
    }

    #[test]
    fn tema_sepuluh_dan_sistem() {
        assert_eq!(THEMES.len(), 10);
        assert_eq!(resolve_theme(9, true).bg, "#000000");
        assert_eq!(resolve_theme(9, false).bg, "#ffffff");
        assert_eq!(sanitize_theme_index(99), 0);
    }

    #[test]
    fn gaya_tema_empat_dan_terpisah_dari_warna() {
        assert_eq!(
            THEME_STYLES,
            ["Bywan", "Rounded", "Liquid Glass", "Android Modern"]
        );
        assert_eq!(sanitize_theme_style(0), 0);
        assert_eq!(sanitize_theme_style(3), 3);
        assert_eq!(sanitize_theme_style(4), 0);
        assert_eq!(sanitize_theme_style(-1), 0);
        // Lapis warna tetap 10 dan tidak ikut berubah oleh gaya.
        assert_eq!(THEMES.len(), 10);
        assert_eq!(sanitize_theme_index(9), 9);
    }

    #[test]
    fn sinyal_notifikasi_dibersihkan() {
        let s = parse_signal_message(
            "__BYWAN_NOTIFY__{\"kind\":\"notification\",\"title\":\"Halo\",\"body\":\"Isi\"}",
        );
        assert_eq!(
            s,
            Some(Signal::Notification {
                title: "Halo".into(),
                body: "Isi".into()
            })
        );
        assert_eq!(parse_signal_message("judul biasa"), None);
        assert!(!decide_notification(true, "wanna", "wanna", true, false).mark);
        assert!(decide_notification(true, "claude", "wanna", false, false).system);
        assert!(!decide_notification(false, "claude", "wanna", false, false).mark);
    }

    #[test]
    fn unduhan_nama_unik_dan_aman() {
        let dir = Path::new("/tmp/Downloads");
        let p = unique_save_path(dir, "ClipCut.zip", |c| c.ends_with("ClipCut.zip"));
        assert!(p.ends_with("ClipCut (1).zip"));
        assert_eq!(safe_filename("../a<b>.zip"), "a_b_.zip");
        assert_eq!(format_bytes(220 * 1024 * 1024), "220 MB");
    }

    #[test]
    fn manifest_installer_silent_sama_dengan_electron() {
        // Kontrak updater Electron sekarang: installer_url exe NSIS,
        // dijalankan dengan /S ke folder Programs yang sama.
        assert_eq!(SILENT_ARG, "/S");
        assert_eq!(INSTALL_DIR_SUFFIX, "Programs\\Bywan Agent");
        assert_eq!(EXE_NAME, "Bywan Agent.exe");
        let data = serde_json::json!({
            "version": "4.4.0",
            "installer_url": "https://github.com/bywanOS/Bywan/releases/download/v4.4.0/BywanAgent-Setup-4.4.0.exe",
            "sha256": "a".repeat(64),
            "notes": "Versi ringan Tauri"
        });
        let manifest = parse_manifest(&data).unwrap();
        assert_eq!(compare_versions(&manifest.version, "3.9.0"), Some(1));
        assert!(parse_manifest(&serde_json::json!({
            "version": "4.4.0", "zip_url": "https://x/y.zip",
            "sha256": "a".repeat(64)
        }))
        .is_none());
    }

    #[test]
    fn roster_baru_hanya_muse_dan_crosswalk_generik() {
        let accounts = fresh_builtin_accounts();
        assert_eq!(accounts.len(), 2);
        assert_eq!(accounts[0].id, "muse");
        assert_eq!(accounts[0].name, "Muse");
        assert_eq!(accounts[0].profile, "muse");
        assert_eq!(accounts[1].id, "crosswalk");
        assert_eq!(accounts[1].name, "Crosswalk");
        assert!(!accounts[1].url.contains("bywanbridge"));
        assert!(accounts
            .iter()
            .all(|a| !["grup", "wanna", "allfaa"].contains(&a.id.as_str())));
    }

    #[test]
    fn roster_lama_dan_rename_bawaan_tidak_menyentuh_sesi() {
        let mut names = std::collections::HashMap::new();
        names.insert("wanna".to_string(), "Desainku".to_string());
        names.insert("grup".to_string(), "Ruangku".to_string());
        let accounts = merge_accounts(&legacy_builtin_ids(), true, &names, &[]);
        assert_eq!(accounts.len(), 8);
        let wanna = accounts.iter().find(|a| a.id == "wanna").unwrap();
        assert_eq!(wanna.name, "Desainku");
        assert_eq!(wanna.profile, "wanna");
        assert_eq!(wanna.url, "https://muse.ai");
        assert_eq!(wanna.service, "muse");
        // Crosswalk lama tetap ruangnya; yang generik hanya instalasi baru.
        let cw = accounts.iter().find(|a| a.id == "crosswalk").unwrap();
        assert!(cw.url.contains("bywanbridge"));
        // Nama tidak valid / id di luar roster dibuang sanitasi.
        names.insert("muse".to_string(), "X".to_string());
        names.insert("claude".to_string(), "   ".to_string());
        let clean = sanitize_account_names(&names, &legacy_builtin_ids());
        assert_eq!(clean.len(), 2);
        assert!(validate_name("  Nama   Baru ").is_ok());
        assert!(validate_name("").is_err());
    }

    #[test]
    fn preset_semua_layanan_dan_service_custom() {
        let ids: Vec<String> = presets()
            .iter()
            .map(|p| p["id"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            ids,
            [
                "muse",
                "claude",
                "chatgpt",
                "gemini",
                "whatsapp",
                "crosswalk",
                "perplexity",
                "grok",
                "custom"
            ]
        );
        assert_eq!(service_for_url("https://claude.ai/chat"), "claude");
        assert_eq!(service_for_url("https://contoh.ai"), "custom");
        assert_eq!(sanitize_service("whatsapp"), "whatsapp");
        assert_eq!(sanitize_service("aneh"), "custom");
        // Sanitasi roster: duplikat/id asing dibuang, kosong -> default.
        assert_eq!(
            sanitize_builtin_ids(&["muse".into(), "muse".into(), "x".into()], false),
            ["muse"]
        );
        assert_eq!(sanitize_builtin_ids(&[], false), fresh_builtin_ids());
        assert_eq!(sanitize_builtin_ids(&[], true), legacy_builtin_ids());
    }

    #[test]
    fn layout_tombol_overlay_popout_di_dalam_jendela() {
        assert_eq!(clamp_button_pos(None, 1280, 820), (12, 12));
        assert_eq!(clamp_button_pos(Some((9999, 9999)), 1280, 820), (1219, 759));
        let content = Rect {
            x: 100,
            y: 50,
            width: 1280,
            height: 820,
        };
        let overlay = overlay_bounds(content, "agents", (12, 12));
        assert_eq!(overlay.width, 360);
        assert!(overlay.x >= content.x && overlay.y + overlay.height <= content.y + content.height);
        let popout = popout_bounds(content, (12, 750));
        assert_eq!(popout.width, 380);
        assert!(popout.y + popout.height <= content.y + content.height);
        // Pengaturan sejangkar dengan daftar agent: kiri-atas sama,
        // tidak melompat ke kanan saat pindah agents<->settings.
        let settings = overlay_bounds(content, "settings", (12, 12));
        assert_eq!(settings.width, 460);
        assert_eq!((settings.x, settings.y), (overlay.x, overlay.y));
        assert_eq!(settings.height, overlay.height);
        // Jangkar dekat kanan/bawah: clamp di dalam jendela saja.
        for kind in ["agents", "settings"] {
            let clamped = overlay_bounds(content, kind, (1200, 750));
            assert!(clamped.x >= content.x + 12);
            assert!(clamped.x + clamped.width <= content.x + content.width - 12);
            assert!(clamped.y >= content.y + 12);
            assert!(clamped.y + clamped.height <= content.y + content.height - 12);
        }
    }

    #[test]
    fn avatar_data_url_validasi_dan_sanitasi() {
        let ok = "data:image/webp;base64,UklGRg==";
        assert_eq!(validate_avatar_data_url(ok).unwrap(), ok);
        assert!(validate_avatar_data_url("data:image/png;base64,iVBORw0=").is_ok());
        assert!(validate_avatar_data_url("data:image/jpeg;base64,/9j/4AAQ").is_ok());
        // SVG/script, URL luar, dan base64 kotor ditolak.
        assert!(validate_avatar_data_url("data:image/svg+xml;base64,PHN2Zz4=").is_err());
        assert!(validate_avatar_data_url("https://contoh.ai/avatar.png").is_err());
        assert!(validate_avatar_data_url("data:image/png;base64,abc def").is_err());
        assert!(validate_avatar_data_url("data:image/png;base64,").is_err());
        let big = format!(
            "data:image/png;base64,{}",
            "A".repeat(MAX_AVATAR_DATA_URL_LEN)
        );
        assert!(validate_avatar_data_url(&big).is_err());
        // Sanitasi: hanya id roster + avatar valid yang bertahan;
        // state lama tanpa avatar = map kosong.
        let mut stored = std::collections::HashMap::new();
        stored.insert("muse".to_string(), ok.to_string());
        stored.insert("hantu".to_string(), ok.to_string());
        stored.insert("claude".to_string(), "bukan-gambar".to_string());
        let clean = sanitize_account_avatars(&stored, &["muse".into(), "claude".into()]);
        assert_eq!(clean.len(), 1);
        assert_eq!(clean.get("muse").map(String::as_str), Some(ok));
        assert!(
            sanitize_account_avatars(&std::collections::HashMap::new(), &["muse".into()])
                .is_empty()
        );
    }

    #[test]
    fn memory_saver_keeps_active_recent_and_downloads() {
        let idle = vec![
            ("a".to_string(), 9999),
            ("b".to_string(), 600),
            ("c".to_string(), 900),
            ("d".to_string(), 120),
            ("e".to_string(), 800),
        ];
        // a aktif, d paling baru dipakai, e sedang unduh -> b,c saja.
        assert_eq!(
            memory_saver_candidates("a", &idle, &["e".to_string()]),
            vec!["b".to_string(), "c".to_string()]
        );
        assert!(memory_saver_candidates("a", &idle[..2], &[]).is_empty());
    }

    #[test]
    fn popup_about_blank_tetap_di_app() {
        assert_eq!(url_action("about"), UrlAction::InApp);
        assert_eq!(url_action("https"), UrlAction::InApp);
        assert_eq!(url_action("http"), UrlAction::InApp);
        assert_eq!(url_action("blob"), UrlAction::InApp);
        assert_eq!(url_action("mailto"), UrlAction::External);
        assert_eq!(url_action("tel"), UrlAction::External);
        assert_eq!(url_action("ms-windows-store"), UrlAction::Deny);
        assert_eq!(url_action("data"), UrlAction::Deny);
        assert_eq!(url_action("javascript"), UrlAction::Deny);
    }
}
