//! Logika murni Bywan Agent (tanpa Tauri/DOM), port dari modul Electron
//! accounts/custom/themes/notify/downloads/update/layout supaya aturan
//! yang sama diuji di sini.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const VERSION: &str = "4.0.2";
pub const UPDATE_MANIFEST_URL: &str = "https://bywan.my.id/bywan-agent/update.json";
/// Folder install yang sama dengan installer Electron, dipaksa hook NSIS.
pub const INSTALL_DIR_SUFFIX: &str = "Programs\\Bywan Agent";
pub const EXE_NAME: &str = "Bywan Agent.exe";
/// Argumen silent yang dipakai updater Electron sekarang dan updater Tauri.
pub const SILENT_ARG: &str = "/S";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub role: String,
    pub url: String,
    /// Folder data WebView2 per agent (relatif folder profiles).
    pub profile: String,
    #[serde(default)]
    pub custom: bool,
}

pub fn builtin_accounts() -> Vec<Account> {
    let rows = [
        (
            "grup",
            "Grup",
            "Panel grup agent",
            "https://muse.ai/library/artifacts/agent-group-chat-bd2a89391db54301ab96b480cb4f73ab",
            "wanna",
        ),
        ("wanna", "Wanna", "Muse, desain", "https://muse.ai", "wanna"),
        (
            "allfaa",
            "ALLFAA",
            "Muse, konten",
            "https://muse.ai",
            "allfaa",
        ),
        (
            "claude",
            "Claude",
            "Riset, penulisan, review",
            "https://claude.ai",
            "claude",
        ),
        (
            "chatgpt",
            "ChatGPT",
            "Teknis, coding, QA",
            "https://chatgpt.com",
            "chatgpt",
        ),
        (
            "crosswalk",
            "Crosswalk",
            "Ruang bywanbridge",
            "https://crosswalk.to/me#cw=bywanbridge",
            "crosswalk",
        ),
        (
            "gemini",
            "Gemini",
            "Google Gemini, riset & multimodal",
            "https://gemini.google.com",
            "gemini",
        ),
        (
            "whatsapp",
            "WhatsApp",
            "Chat WhatsApp Web",
            "https://web.whatsapp.com",
            "whatsapp",
        ),
    ];
    rows.into_iter()
        .map(|(id, name, role, url, profile)| Account {
            id: id.into(),
            name: name.into(),
            role: role.into(),
            url: url.into(),
            profile: profile.into(),
            custom: false,
        })
        .collect()
}

// --- Agent custom -------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CustomRecord {
    pub id: String,
    pub name: String,
    pub url: String,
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

pub fn validate_custom_input(name: &str, url: &str) -> Result<(String, String), String> {
    let clean_name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean_name.is_empty() {
        return Err("Nama agent belum diisi.".into());
    }
    if clean_name.chars().count() > MAX_NAME_LENGTH {
        return Err(format!("Nama agent maksimal {MAX_NAME_LENGTH} karakter."));
    }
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

pub fn sanitize_custom_accounts(value: &[CustomRecord]) -> Vec<CustomRecord> {
    let builtin: Vec<String> = builtin_accounts().into_iter().map(|a| a.id).collect();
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
        clean.push(CustomRecord {
            id: record.id.clone(),
            name,
            url,
        });
    }
    clean
}

pub fn merge_accounts(custom: &[CustomRecord]) -> Vec<Account> {
    let mut accounts = builtin_accounts();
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
            role: host,
            url: record.url,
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
pub const THEME_STYLES: [&str; 4] = ["Bywan Kaku", "Rounded", "Liquid Glass", "Android Modern"];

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
    if kind == "settings" {
        let width = 460.min((content.width - margin * 2).max(300));
        let height = 744.min((content.height - margin * 2).max(240));
        return Rect {
            x: content.x + content.width - width - margin,
            y: content.y + margin,
            width,
            height,
        };
    }
    let width = 300.min((content.width - margin * 2).max(260));
    let height = 704.min((content.height - margin * 2).max(240));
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
    let width = 320.min((content.width - margin * 2).max(240));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_grup_wanna_satu_profil_lainnya_terpisah() {
        let accounts = builtin_accounts();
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
            },
            CustomRecord {
                id: "wanna".into(),
                name: "B".into(),
                url: "https://b.ai".into(),
            },
            CustomRecord {
                id: "custom-abc123".into(),
                name: "C".into(),
                url: "https://c.ai".into(),
            },
        ];
        assert_eq!(sanitize_custom_accounts(&records).len(), 1);
        assert_eq!(merge_accounts(&records).len(), 9);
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
            ["Bywan Kaku", "Rounded", "Liquid Glass", "Android Modern"]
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
            "version": "4.0.2",
            "installer_url": "https://github.com/bywanOS/Bywan/releases/download/v4.0.2/BywanAgent-Setup-4.0.2.exe",
            "sha256": "a".repeat(64),
            "notes": "Versi ringan Tauri"
        });
        let manifest = parse_manifest(&data).unwrap();
        assert_eq!(compare_versions(&manifest.version, "3.9.0"), Some(1));
        assert!(parse_manifest(&serde_json::json!({
            "version": "4.0.2", "zip_url": "https://x/y.zip",
            "sha256": "a".repeat(64)
        }))
        .is_none());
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
        assert!(overlay.x >= content.x && overlay.y + overlay.height <= content.y + content.height);
        let popout = popout_bounds(content, (12, 750));
        assert!(popout.y + popout.height <= content.y + content.height);
    }
}
