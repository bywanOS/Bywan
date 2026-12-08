//! Logika murni Bywan Agent (tanpa Tauri/DOM), port dari modul Electron
//! accounts/custom/themes/notify/downloads/update/layout supaya aturan
//! yang sama diuji di sini.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const VERSION: &str = "4.8.8";
/// Agent tidak aktif lebih lama dari ini ditutup mesinnya (hemat memori).
/// Grace sesudah pindah agent: cukup buat balik cepat tanpa muat
/// ulang, sesudah itu hanya renderer agent aktif yang hidup.
pub const MEMORY_SAVER_IDLE_SECS: u64 = 90;
/// Jendela diminimize: agent aktif pun ditutup sesudah batas ini,
/// dibuka lagi otomatis saat jendela kembali.
pub const MEMORY_SAVER_MINIMIZED_SECS: u64 = 300;
pub const UPDATE_MANIFEST_URL: &str = "https://bywan.my.id/bywan-agent/update.json";
/// Folder install yang sama dengan installer Electron, dipaksa hook NSIS.
pub const INSTALL_DIR_SUFFIX: &str = "Programs\\Bywan Agent";
pub const EXE_NAME: &str = "Bywan Agent.exe";
/// Argumen silent yang dipakai updater Electron sekarang dan updater Tauri.
pub const SILENT_ARG: &str = "/S";
/// Agent bawaan Bywan Talk (ruang grup realtime), selalu urutan pertama.
/// Space Grup lama sudah dihapus Mr Wan; roster tidak lagi memuatnya.
pub const TALK_ID: &str = "talk";
pub const TALK_PAGE_URL: &str = "http://tauri.localhost/talk/index.html";
/// Prefill Project URL Supabase Mr Wan saja (bukan rahasia). Anon/
/// publishable key TIDAK di-hardcode: diisi sekali di Pengaturan,
/// tersimpan di state, tampil ter-mask. Pengguna lain mengganti
/// URL+key dengan proyek Supabase mereka sendiri.
pub const DEFAULT_TALK_SUPABASE_URL: &str = "https://myrvoiwptylzjwcgiqnk.supabase.co";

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

/// Host login/OAuth: popup-nya wajib tetap di app supaya sesi agent
/// ikut; melemparnya ke Chrome memutus alur login.
pub fn is_auth_host(host: &str) -> bool {
    let h = host.trim_start_matches("www.").to_ascii_lowercase();
    matches!(h.as_str(),
        "accounts.google.com" | "login.microsoftonline.com"
        | "login.live.com" | "appleid.apple.com"
        | "github.com" | "auth.openai.com")
        || h.starts_with("accounts.") || h.starts_with("login.")
        || h.starts_with("auth.") || h.contains(".auth0.com")
}

/// Setting "buka link di browser eksternal": hanya http/https ke
/// host di luar host agent (subdomain agent tetap di app) dan bukan
/// host login. Navigasi internal agent tidak pernah dilempar keluar.
pub fn should_open_external(enabled: bool, url: &str, account_url: &str) -> bool {
    if !enabled { return false; }
    let Ok(parsed) = url::Url::parse(url) else { return false };
    if !matches!(parsed.scheme(), "http" | "https") { return false; }
    let Some(host) = parsed.host_str() else { return false };
    !is_auth_host(host) && !host_matches_account(url, account_url)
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

/// Agent Grup/Talk bawaan: halaman Bywan Talk lokal terbundel di app (src/talk), profil
/// WebView2 sendiri "talk" (sesi login pemilik Talk terpisah dari
/// semua agent lain). URL halaman tetap; config Supabase diteruskan
/// sekali lewat fragment saat webview dibuat/config berubah
/// (talk_launch_url), tidak pernah jadi bagian URL tersimpan.
pub fn talk_account() -> Account {
    account(
        TALK_ID,
        "Grup / Talk",
        "",
        "",
        TALK_PAGE_URL,
        "talk",
        "talk",
    )
}

/// Roster bawaan instalasi baru: Grup/Talk pertama, lalu satu Muse +
/// Crosswalk generik. Layanan lain ditambah sendiri lewat tombol +.
pub fn fresh_builtin_accounts() -> Vec<Account> {
    vec![
        talk_account(),
        account(
            "muse",
            "Muse",
            "",
            "",
            "https://muse.ai",
            "muse",
            "muse",
        ),
        account(
            "crosswalk",
            "Crosswalk",
            "",
            "",
            "https://crosswalk.to/me",
            "crosswalk",
            "crosswalk",
        ),
    ]
}

/// Roster bawaan pengguna lama (state file sudah ada sebelum v4.1.0):
/// dipertahankan persis — id, nama, peran, URL, dan folder sesi tidak
/// disentuh migrasi. Wanna memakai profil "wanna" seperti semula.
/// v4.6.0: Grup/Talk di urutan pertama. v4.7.0: Grup lama
/// (Space yang sudah dihapus) dicabut dari roster.
pub fn legacy_builtin_accounts() -> Vec<Account> {
    vec![
        talk_account(),
        account(
            "wanna",
            "Wanna",
            "",
            "",
            "https://muse.ai",
            "wanna",
            "muse",
        ),
        account(
            "allfaa",
            "ALLFAA",
            "",
            "",
            "https://muse.ai",
            "allfaa",
            "muse",
        ),
        account(
            "claude",
            "Claude",
            "",
            "",
            "https://claude.ai",
            "claude",
            "claude",
        ),
        account(
            "chatgpt",
            "ChatGPT",
            "",
            "",
            "https://chatgpt.com",
            "chatgpt",
            "chatgpt",
        ),
        account(
            "crosswalk",
            "Crosswalk",
            "",
            "",
            "https://crosswalk.to/me#cw=bywanbridge",
            "crosswalk",
            "crosswalk",
        ),
        account(
            "gemini",
            "Gemini",
            "",
            "",
            "https://gemini.google.com",
            "gemini",
            "gemini",
        ),
        account(
            "whatsapp",
            "WhatsApp",
            "",
            "",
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
    ids.push("grup".to_string()); // id pensiun, dikenali lalu dibuang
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
        // Migrasi v4.6.0: roster tersimpan dari versi lama belum punya
        // "talk"; sisipkan di urutan pertama, urutan/sesi lain persis.
        // Talk bawaan tidak bisa dihapus dari UI, jadi selalu hadir.
        out.retain(|id| id != TALK_ID && id != "grup");
        out.insert(0, TALK_ID.to_string());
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

/// Keterangan opsional per agent: kosong = tidak tampil di daftar
/// (default bersih, tanpa label bawaan). Maks 40 karakter.
pub fn validate_note(note: &str) -> String {
    note.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_NAME_LENGTH)
        .collect()
}

pub fn sanitize_account_notes(
    value: &std::collections::HashMap<String, String>,
    valid_ids: &[String],
) -> std::collections::HashMap<String, String> {
    value
        .iter()
        .filter(|(id, _)| valid_ids.contains(id))
        .filter_map(|(id, note)| {
            let clean = validate_note(note);
            if clean.is_empty() { None } else { Some((id.clone(), clean)) }
        })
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

// --- Avatar otomatis ----------------------------------------------------
//
// Avatar terdeteksi dari halaman agent itu sendiri oleh init.js
// (elemen avatar/profil di DOM, og:image, favicon), dikecilkan di
// halaman jadi persegi maks 256px, lalu dikirim ke app lewat jembatan
// sinyal judul yang sama dengan notifikasi, terpotong-potong (chunk)
// supaya satu judul tidak membawa data URL utuh. Kalau canvas halaman
// ter-taint CORS, halaman mengirim URL gambarnya saja dan app
// mengambilnya TANPA cookie/token sesi (fetch polos, validasi ketat
// di bawah). URL sumber tidak pernah disimpan — bisa berisi token
// tanda tangan CDN — hanya hash-nya untuk dedupe. Avatar otomatis
// tersimpan terpisah dari avatar manual: manual selalu menang, hapus
// manual kembali ke otomatis, tanpa keduanya ikon merek tampil.

pub const AVATAR_PREFIX: &str = "__BYWAN_AVATAR__";
/// Batas byte gambar hasil fetch URL fallback. Lebih kecil dari batas
/// data URL karena base64 menggelembung ~4/3: 384 KiB mentah menjadi
/// data URL di bawah MAX_AVATAR_DATA_URL_LEN (512 KiB).
pub const MAX_AUTO_AVATAR_FETCH_BYTES: usize = 384 * 1024;
/// Dimensi maks gambar fetch fallback (tidak bisa dikecilkan tanpa
/// decoder gambar di Rust; jalur canvas halaman selalu maks 256px).
pub const MAX_AUTO_AVATAR_DIMENSION: u32 = 1024;
pub const MAX_AVATAR_CHUNKS: usize = 128;
pub const MAX_AVATAR_CHUNK_LEN: usize = 8192;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoAvatarRecord {
    pub data_url: String,
    /// Hash dedupe: FNV-1a data URL (jalur chunk) atau URL sumber
    /// (jalur fetch). Bukan untuk keamanan, hanya "sudah sama belum".
    pub hash: String,
    /// dom | og | favicon (asal deteksi di halaman).
    pub source: String,
}

pub fn sanitize_avatar_source(value: &str) -> String {
    match value {
        "dom" | "og" | "favicon" => value.to_string(),
        _ => "dom".into(),
    }
}

/// Avatar otomatis valid saja, untuk id yang masih ada di roster.
/// State lama tanpa field ini menghasilkan map kosong.
pub fn sanitize_auto_avatars(
    value: &std::collections::HashMap<String, AutoAvatarRecord>,
    roster: &[Account],
) -> std::collections::HashMap<String, AutoAvatarRecord> {
    value
        .iter()
        .filter(|(id, _)| {
            roster
                .iter()
                .any(|a| &a.id == *id && auto_avatar_allowed(a))
        })
        .filter_map(|(id, record)| {
            let data_url = validate_avatar_data_url(&record.data_url).ok()?;
            let hash = record.hash.trim();
            if hash.is_empty()
                || hash.len() > 64
                || !hash.chars().all(|c| c.is_ascii_alphanumeric())
            {
                return None;
            }
            Some((
                id.clone(),
                AutoAvatarRecord {
                    data_url,
                    hash: hash.to_string(),
                    source: sanitize_avatar_source(&record.source),
                },
            ))
        })
        .collect()
}

/// Agent berbrand (bawaan/preset Claude/ChatGPT/Crosswalk/Gemini/
/// WhatsApp/Perplexity/Grok/Talk) selalu ikon brand-nya; avatar
/// otomatis dari halaman tidak boleh menimpanya (ChatGPT pernah
/// tampil logo mirip HeyGen, Gemini wordmark penuh). Pengecualian
/// hanya avatar manual. Muse ikut berbrand (Mr Wan 2026-12-09
/// 01:23: avatar profil lingkaran di tile kotak = dobel bentuk;
/// tile brand Muse full-bleed satu bentuk). Otomatis hanya
/// agent kustom tanpa brand (service custom).
pub fn auto_avatar_allowed(account: &Account) -> bool {
    account.service == "custom"
}

/// Avatar yang tampil: unggahan manual selalu menimpa; otomatis
/// hanya untuk agent yang diizinkan (auto_avatar_allowed); tanpa
/// keduanya None (ikon merek / ikon tombol bawaan).
pub fn effective_avatar(
    manual: Option<&String>,
    auto: Option<&AutoAvatarRecord>,
    auto_allowed: bool,
) -> Option<String> {
    manual.cloned().or_else(|| {
        if auto_allowed {
            auto.map(|r| r.data_url.clone())
        } else {
            None
        }
    })
}

/// FNV-1a 64-bit sebagai hex 16 digit. Harus sama persis dengan
/// implementasi BigInt di init.js (id chunk + dedupe dua sisi).
pub fn fnv1a64_hex(value: &str) -> String {
    let mut hash: u64 = 14695981039346656037;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(1099511628211);
    }
    format!("{hash:016x}")
}

#[derive(Clone, Debug, PartialEq)]
pub enum AvatarSignal {
    /// Potongan data URL hasil kecilkan canvas halaman.
    Chunk {
        id: String,
        seq: usize,
        total: usize,
        source: String,
        data: String,
    },
    /// URL gambar yang tidak bisa dikonversi di halaman (CORS);
    /// app mengambilnya tanpa cookie, dengan validasi ketat.
    Url {
        url: String,
        hash: String,
        source: String,
    },
}

pub fn parse_avatar_message(message: &str) -> Option<AvatarSignal> {
    let json = message.strip_prefix(AVATAR_PREFIX)?;
    let raw: serde_json::Value = serde_json::from_str(json).ok()?;
    let source = sanitize_avatar_source(raw.get("source").and_then(|v| v.as_str()).unwrap_or(""));
    match raw.get("kind")?.as_str()? {
        "chunk" => {
            let id = raw.get("id")?.as_str()?;
            if id.len() != 16 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let total = raw.get("total")?.as_u64()? as usize;
            let seq = raw.get("seq")?.as_u64()? as usize;
            let data = raw.get("data")?.as_str()?;
            if total == 0
                || total > MAX_AVATAR_CHUNKS
                || seq >= total
                || data.is_empty()
                || data.len() > MAX_AVATAR_CHUNK_LEN
            {
                return None;
            }
            Some(AvatarSignal::Chunk {
                id: id.to_string(),
                seq,
                total,
                source,
                data: data.to_string(),
            })
        }
        "url" => {
            let url = raw.get("url")?.as_str()?;
            let hash = raw.get("hash")?.as_str()?;
            if url.is_empty()
                || url.len() > 2048
                || hash.len() != 16
                || !hash.chars().all(|c| c.is_ascii_hexdigit())
                || fnv1a64_hex(url) != hash
            {
                return None;
            }
            Some(AvatarSignal::Url {
                url: url.to_string(),
                hash: hash.to_string(),
                source,
            })
        }
        _ => None,
    }
}

/// Perakit chunk data URL per agent. Chunk boleh datang tidak urut
/// atau dobel; lengkap -> data URL utuh dikembalikan sekali.
#[derive(Clone, Debug, PartialEq)]
pub struct AvatarChunkAssembler {
    id: String,
    total: usize,
    parts: Vec<Option<String>>,
    received: usize,
}

impl AvatarChunkAssembler {
    pub fn new(id: String, total: usize) -> Self {
        Self {
            id,
            total,
            parts: vec![None; total],
            received: 0,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn total(&self) -> usize {
        self.total
    }

    pub fn push(&mut self, seq: usize, data: String) -> Option<String> {
        if seq >= self.total {
            return None;
        }
        if self.parts[seq].is_none() {
            self.received += 1;
        }
        self.parts[seq] = Some(data);
        if self.received < self.total {
            return None;
        }
        let mut full = String::new();
        for part in &self.parts {
            full.push_str(part.as_deref()?);
        }
        Some(full)
    }
}

pub fn host_of(url: &str) -> Option<String> {
    url::Url::parse(url).ok().and_then(|u| {
        u.host_str()
            .map(|h| h.trim_start_matches("www.").to_ascii_lowercase())
    })
}

/// Halaman yang boleh melaporkan avatar agent ini: host URL agent itu
/// sendiri atau subdomain-nya (mis. muse.ai -> app.muse.ai).
/// Navigasi ke situs lain tidak mengganti avatar agent.
pub fn host_matches_account(page_url: &str, account_url: &str) -> bool {
    let (Some(page), Some(account)) = (host_of(page_url), host_of(account_url)) else {
        return false;
    };
    page == account || page.ends_with(&format!(".{account}"))
}

fn is_public_ip(host: &str) -> Option<bool> {
    let ip: std::net::IpAddr = host.parse().ok()?;
    Some(match ip {
        std::net::IpAddr::V4(v4) => {
            !v4.is_private()
                && !v4.is_loopback()
                && !v4.is_link_local()
                && !v4.is_multicast()
                && !v4.is_broadcast()
                && !v4.is_documentation()
                && !v4.is_unspecified()
        }
        std::net::IpAddr::V6(v6) => {
            let seg = v6.segments();
            !v6.is_loopback()
                && !v6.is_unspecified()
                && !v6.is_multicast()
                && (seg[0] & 0xfe00) != 0xfc00 // unique local fc00::/7
                && (seg[0] & 0xffc0) != 0xfe80 // link local fe80::/10
        }
    })
}

/// URL gambar fallback yang boleh diambil app: hanya https publik
/// (http hanya untuk agent custom lokal http://localhost), tanpa
/// kredensial di URL, port standar, host bukan alamat privat/lokal.
/// Ini pagar SSRF: halaman agent tidak boleh menyuruh app mengambil
/// alamat internal. Pengambilan tanpa cookie/header sesi apa pun.
pub fn validate_auto_avatar_url(raw: &str, account_url: &str) -> Option<String> {
    let parsed = url::Url::parse(raw.trim()).ok()?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    let account_is_local_http =
        account_url.starts_with("http://localhost") || account_url.starts_with("http://127.0.0.1");
    if account_is_local_http && (host == "localhost" || host == "127.0.0.1") {
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return None;
        }
        return Some(parsed.to_string());
    }
    if parsed.scheme() != "https" {
        return None;
    }
    if let Some(port) = parsed.port() {
        if port != 443 {
            return None;
        }
    }
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || !host.contains('.')
    {
        return None;
    }
    if let Some(public) = is_public_ip(&host) {
        if !public {
            return None;
        }
    }
    Some(parsed.to_string())
}

/// Kenali gambar raster dari magic bytes + baca dimensinya dari
/// header (PNG IHDR / JPEG SOF / WebP VP8*), tanpa decoder penuh.
/// SVG/ICO/GIF ditolak sama seperti avatar manual.
pub fn probe_raster_image(bytes: &[u8]) -> Option<(&'static str, u32, u32)> {
    // PNG
    if bytes.len() >= 24
        && bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a])
        && &bytes[12..16] == b"IHDR"
    {
        let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return Some(("image/png", width, height));
    }
    // JPEG: jalan menyusuri marker sampai Start Of Frame.
    if bytes.len() >= 4 && bytes.starts_with(&[0xff, 0xd8]) {
        let mut i = 2usize;
        while i + 4 <= bytes.len() {
            if bytes[i] != 0xff {
                return None;
            }
            let marker = bytes[i + 1];
            if marker == 0xd9 || marker == 0xda {
                return None; // EOI / SOS sebelum SOF: tidak terbaca
            }
            if marker == 0x01 || (0xd0..=0xd8).contains(&marker) {
                i += 2;
                continue;
            }
            let len = usize::from(u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]));
            let is_sof = matches!(
                marker,
                0xc0 | 0xc1
                    | 0xc2
                    | 0xc3
                    | 0xc5
                    | 0xc6
                    | 0xc7
                    | 0xc9
                    | 0xca
                    | 0xcb
                    | 0xcd
                    | 0xce
                    | 0xcf
            );
            if is_sof {
                // Cukup byte header SOF-nya; sisa segmen tidak perlu ada.
                if len < 7 || i + 9 > bytes.len() {
                    return None;
                }
                let height = u32::from(u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]));
                let width = u32::from(u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]));
                return Some(("image/jpeg", width, height));
            }
            if len < 2 || i + 2 + len > bytes.len() {
                return None;
            }
            i += 2 + len;
        }
        return None;
    }
    // WebP
    if bytes.len() >= 30 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        let le24 = |at: usize| -> u32 {
            u32::from(bytes[at])
                | (u32::from(bytes[at + 1]) << 8)
                | (u32::from(bytes[at + 2]) << 16)
        };
        return match &bytes[12..16] {
            b"VP8X" => Some(("image/webp", le24(24) + 1, le24(27) + 1)),
            b"VP8L" if bytes[20] == 0x2f => {
                let bits = u32::from_le_bytes(bytes[21..25].try_into().ok()?);
                Some((
                    "image/webp",
                    (bits & 0x3fff) + 1,
                    ((bits >> 14) & 0x3fff) + 1,
                ))
            }
            b"VP8 " if &bytes[23..26] == [0x9d, 0x01, 0x2a] => {
                let width = u32::from(u16::from_le_bytes([bytes[26], bytes[27]])) & 0x3fff;
                let height = u32::from(u16::from_le_bytes([bytes[28], bytes[29]])) & 0x3fff;
                Some(("image/webp", width, height))
            }
            _ => None,
        };
    }
    None
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            u32::from(chunk[0]),
            u32::from(*chunk.get(1).unwrap_or(&0)),
            u32::from(*chunk.get(2).unwrap_or(&0)),
        ];
        let n = (b[0] << 16) | (b[1] << 8) | b[2];
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Gambar hasil fetch fallback -> data URL tersimpan, dengan batas
/// yang sama seperti avatar manual: png/jpeg/webp saja, data URL
/// maks 512 KiB, dimensi wajar (bom dekompresi ditolak di header).
pub fn fetched_avatar_data_url(bytes: &[u8]) -> Result<String, String> {
    if bytes.is_empty() || bytes.len() > MAX_AUTO_AVATAR_FETCH_BYTES {
        return Err("Gambar avatar terlalu besar.".into());
    }
    let (mime, width, height) = probe_raster_image(bytes)
        .ok_or_else(|| "Avatar harus gambar PNG, JPEG, atau WebP.".to_string())?;
    if width == 0
        || height == 0
        || width > MAX_AUTO_AVATAR_DIMENSION
        || height > MAX_AUTO_AVATAR_DIMENSION
    {
        return Err("Dimensi gambar avatar tidak wajar.".into());
    }
    validate_avatar_data_url(&format!("data:{mime};base64,{}", base64_encode(bytes)))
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
    /// Keterangan opsional; state lama tanpa field = kosong.
    #[serde(default)]
    pub note: String,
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
        | "grok" | "talk" => value.to_string(),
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
    if host == "tauri.localhost" || host == "bywan.my.id" {
        let path = url::Url::parse(url)
            .map(|u| u.path().to_string())
            .unwrap_or_default();
        if path.starts_with("/talk") || path.starts_with("/bywan-talk") {
            return "talk".into();
        }
    }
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
            note: validate_note(&record.note),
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
    notes: &std::collections::HashMap<String, String>,
    custom: &[CustomRecord],
) -> Vec<Account> {
    let mut accounts = builtin_accounts_for(builtin_ids, legacy, names);
    for account in accounts.iter_mut() {
        let note = notes
            .get(&account.id)
            .map(|n| validate_note(n))
            .unwrap_or_default();
        account.role = note.clone();
        account.short_role = note;
    }
    for record in sanitize_custom_accounts(custom) {
        let note = notes
            .get(&record.id)
            .map(|n| validate_note(n))
            .unwrap_or_else(|| validate_note(&record.note));
        accounts.push(Account {
            profile: record.id.clone(),
            id: record.id,
            name: record.name,
            role: note.clone(),
            short_role: note,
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

// --- Bywan Talk config --------------------------------------------------
//
// Project URL + anon/publishable key Supabase disimpan di state app
// (Pengaturan -> Bywan Talk), tidak di-hardcode. Key hanya pernah
// keluar dari proses utama sebagai fragment sekali pakai ke halaman
// Talk (talk_launch_url); halaman menyimpannya di localStorage profil
// "talk" lalu menghapus fragment dari URL. Public state ke shell hanya
// membawa bentuk ter-mask (mask_talk_key), tidak pernah key mentah.

/// Validasi config Talk: URL harus https://<ref>.supabase.co, key
/// anon/publishable non-kosong tanpa spasi. service_role/secret key
/// ditolak tegas: itu kredensial admin, tidak pernah masuk aplikasi.
pub fn validate_talk_config(url: &str, anon_key: &str) -> Result<(String, String), String> {
    let clean_url = url.trim().trim_end_matches('/').to_string();
    let parsed = url::Url::parse(&clean_url)
        .map_err(|_| "Project URL harus bentuk https://xxxx.supabase.co".to_string())?;
    let host_ok = parsed
        .host_str()
        .is_some_and(|h| h.ends_with(".supabase.co") && h.len() > ".supabase.co".len());
    if parsed.scheme() != "https" || !host_ok || parsed.path() != "/" {
        return Err("Project URL harus bentuk https://xxxx.supabase.co".into());
    }
    let key = anon_key.trim().to_string();
    if key.is_empty() {
        return Err("Anon/publishable key belum diisi.".into());
    }
    if key.chars().any(|c| c.is_whitespace()) || key.len() > 512 {
        return Err("Anon/publishable key tidak terbaca.".into());
    }
    if key.starts_with("sb_secret_") || key.contains("service_role") {
        return Err("Itu secret/service_role key. Pakai anon/publishable key saja.".into());
    }
    Ok((clean_url, key))
}

/// Bentuk tampil key di Pengaturan: ter-mask, hanya 4 karakter
/// terakhir untuk memastikan key mana yang tersimpan.
pub fn mask_talk_key(anon_key: &str) -> String {
    let key = anon_key.trim();
    if key.is_empty() {
        return String::new();
    }
    let tail: String = key
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("••••••••{tail}")
}

fn base64_url_encode(bytes: &[u8]) -> String {
    base64_encode(bytes)
        .replace('+', "-")
        .replace('/', "_")
        .trim_end_matches('=')
        .to_string()
}

/// URL muat tab Talk. Config lengkap -> fragment sekali pakai
/// `#bywan-talk-config=<base64url JSON {url, anonKey, themeStyle,
/// theme}>`; halaman Talk membacanya sekali, menyimpan config +
/// tema app ke localStorage profilnya, lalu menghapus fragment
/// (history.replaceState) jadi reload/riwayat tidak membawa key.
/// Tema (gaya x warna) selalu ikut supaya Talk mengikuti tema
/// Bywan Agent; config belum lengkap -> fragment tema saja
/// `#themeStyle=<i>&theme=<i>`, halaman menampilkan form setup-nya
/// sendiri dengan tema app.
pub fn talk_launch_url(
    supabase_url: &str,
    anon_key: &str,
    theme_style: usize,
    theme: usize,
    language: &str,
    avatars: &std::collections::HashMap<String, String>,
) -> String {
    let style = sanitize_theme_style(theme_style as i64);
    let color = sanitize_theme_index(theme as i64);
    // Avatar agent (nama -> data URL efektif, manual menang atas
    // otomatis) ikut fragment: Talk meng-uploadnya ke bucket
    // talk-avatars dan menyimpannya sebagai foto anggota yang
    // namanya cocok (autosync foto). Hanya data URL gambar valid.
    let clean_avatars: std::collections::HashMap<&str, &str> = avatars
        .iter()
        .filter(|(name, data)| {
            !name.trim().is_empty() && validate_avatar_data_url(data).is_ok()
        })
        .map(|(name, data)| (name.as_str(), data.as_str()))
        .collect();
    match validate_talk_config(supabase_url, anon_key) {
        Ok((url, key)) => {
            let payload = serde_json::json!({
                "url": url, "anonKey": key,
                "themeStyle": style, "theme": color,
                "lang": if language == "en" { "en" } else { "id" },
                "avatars": clean_avatars,
            })
            .to_string();
            format!(
                "{TALK_PAGE_URL}#bywan-talk-config={}",
                base64_url_encode(payload.as_bytes())
            )
        }
        Err(_) => format!("{TALK_PAGE_URL}#themeStyle={style}&theme={color}&lang={}", if language == "en" { "en" } else { "id" }),
    }
}

/// URL yang boleh masuk riwayat navigasi shell: fragment config Talk
/// tidak pernah disimpan di riwayat (key tidak ikut tercatat).
pub fn history_url(account_id: &str, url: &str) -> String {
    if account_id == TALK_ID {
        match url.split_once('#') {
            Some((base, _)) => base.to_string(),
            None => url.to_string(),
        }
    } else {
        url.to_string()
    }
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
pub const THEME_STYLES: [&str; 5] = [
    "Bywan",
    "Rounded",
    "Liquid Glass",
    "Android Modern",
    "Nebula",
];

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
    PageBg { lum_milli: u32 },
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
        "page-bg" => Some(Signal::PageBg {
            lum_milli: raw
                .get("lum")
                .and_then(|v| v.as_u64())
                .unwrap_or(0)
                .min(1000) as u32,
        }),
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

/// Pilih agent yang mesinnya boleh ditutup hemat memori: SATU
/// renderer aktif saja. Semua agent tidak aktif idle >= grace
/// ditutup (tidak ada pengecualian "terakhir dipakai"), kecuali
/// sedang mengunduh. Sesi login tetap di folder profilnya dan URL
/// terakhir disimpan shell, jadi dibuka lagi kembali ke halaman
/// yang sama. `idle_secs` = (id, detik sejak terakhir dipakai)
/// hanya untuk agent yang webview-nya sedang hidup.
pub fn memory_saver_candidates(
    active_id: &str,
    idle_secs: &[(String, u64)],
    downloading: &[String],
) -> Vec<String> {
    idle_secs
        .iter()
        .filter(|(id, secs)| {
            id != active_id
                && *secs >= MEMORY_SAVER_IDLE_SECS
                && !downloading.contains(id)
        })
        .map(|(id, _)| id.clone())
        .collect()
}

/// Agent aktif boleh ditutup hanya saat jendela diminimize lama
/// dan tidak sedang mengunduh; restore jendela membukanya lagi.
pub fn minimized_unload_due(minimized_secs: u64, downloading: bool) -> bool {
    minimized_secs >= MEMORY_SAVER_MINIMIZED_SECS && !downloading
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_tanpa_grup_profil_terpisah() {
        let accounts = legacy_builtin_accounts();
        // v4.7.0: Talk pertama, Grup lama (Space terhapus) tidak ada.
        assert_eq!(accounts.len(), 8);
        assert_eq!(accounts[0].id, "talk");
        assert_eq!(accounts[0].profile, "talk");
        assert_eq!(accounts[1].id, "wanna");
        assert!(accounts.iter().all(|a| a.id != "grup"));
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
                note: String::new(),
            },
            CustomRecord {
                id: "wanna".into(),
                name: "B".into(),
                url: "https://b.ai".into(),
                service: String::new(),
                note: String::new(),
            },
            CustomRecord {
                id: "custom-abc123".into(),
                name: "C".into(),
                url: "https://c.ai".into(),
                service: String::new(),
                note: String::new(),
            },
        ];
        assert_eq!(sanitize_custom_accounts(&records).len(), 1);
        let names = std::collections::HashMap::new();
        assert_eq!(
            merge_accounts(&legacy_builtin_ids(), true, &names, &std::collections::HashMap::new(), &records).len(),
            9
        );
        assert_eq!(
            merge_accounts(&fresh_builtin_ids(), false, &names, &std::collections::HashMap::new(), &records).len(),
            4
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
    fn gaya_tema_lima_dan_terpisah_dari_warna() {
        // Nebula ditambah di akhir (indeks 4): indeks gaya lama tidak
        // bergeser, pilihan tersimpan pengguna lama tetap sama.
        assert_eq!(
            THEME_STYLES,
            [
                "Bywan",
                "Rounded",
                "Liquid Glass",
                "Android Modern",
                "Nebula"
            ]
        );
        assert_eq!(sanitize_theme_style(0), 0);
        assert_eq!(sanitize_theme_style(3), 3);
        assert_eq!(sanitize_theme_style(4), 4);
        assert_eq!(sanitize_theme_style(5), 0);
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
            "version": "4.5.0",
            "installer_url": "https://github.com/bywanOS/Bywan/releases/download/v4.5.0/BywanAgent-Setup-4.5.0.exe",
            "sha256": "a".repeat(64),
            "notes": "Versi ringan Tauri"
        });
        let manifest = parse_manifest(&data).unwrap();
        assert_eq!(compare_versions(&manifest.version, "3.9.0"), Some(1));
        assert!(parse_manifest(&serde_json::json!({
            "version": "4.5.0", "zip_url": "https://x/y.zip",
            "sha256": "a".repeat(64)
        }))
        .is_none());
    }

    #[test]
    fn roster_baru_talk_muse_dan_crosswalk_generik() {
        let accounts = fresh_builtin_accounts();
        assert_eq!(accounts.len(), 3);
        assert_eq!(accounts[0].id, "talk");
        assert_eq!(accounts[0].name, "Grup / Talk");
        assert_eq!(accounts[0].url, "http://tauri.localhost/talk/index.html");
        assert_eq!(accounts[0].profile, "talk");
        assert_eq!(accounts[0].service, "talk");
        assert!(!accounts[0].custom);
        assert_eq!(accounts[1].id, "muse");
        assert_eq!(accounts[1].name, "Muse");
        assert_eq!(accounts[1].profile, "muse");
        assert_eq!(accounts[2].id, "crosswalk");
        assert_eq!(accounts[2].name, "Crosswalk");
        assert!(!accounts[2].url.contains("bywanbridge"));
        assert!(accounts
            .iter()
            .all(|a| !["grup", "wanna", "allfaa"].contains(&a.id.as_str())));
    }

    #[test]
    fn roster_lama_dan_rename_bawaan_tidak_menyentuh_sesi() {
        let mut names = std::collections::HashMap::new();
        names.insert("wanna".to_string(), "Desainku".to_string());
        names.insert("grup".to_string(), "Ruangku".to_string());
        let accounts = merge_accounts(&legacy_builtin_ids(), true, &names, &std::collections::HashMap::new(), &[]);
        assert_eq!(accounts.len(), 8);
        assert_eq!(accounts[0].id, "talk");
        assert_eq!(accounts[1].id, "wanna");
        let wanna = accounts.iter().find(|a| a.id == "wanna").unwrap();
        assert_eq!(wanna.name, "Desainku");
        assert_eq!(wanna.profile, "wanna");
        assert_eq!(wanna.url, "https://muse.ai");
        assert_eq!(wanna.service, "muse");
        // Default bersih: tanpa keterangan, label bawaan tidak tampil.
        assert!(accounts.iter().all(|a| a.role.is_empty() && a.short_role.is_empty()));
        // Keterangan terisi tampil, dikosongkan hilang lagi.
        let mut notes = std::collections::HashMap::new();
        notes.insert("wanna".to_string(), "  Desain   brand ".to_string());
        let noted = merge_accounts(&legacy_builtin_ids(), true, &names, &notes, &[]);
        assert_eq!(noted.iter().find(|a| a.id == "wanna").unwrap().short_role, "Desain brand");
        assert_eq!(validate_note(""), "");
        assert_eq!(validate_note(&"x".repeat(50)).chars().count(), 40);
        // Crosswalk lama tetap ruangnya; yang generik hanya instalasi baru.
        let cw = accounts.iter().find(|a| a.id == "crosswalk").unwrap();
        assert!(cw.url.contains("bywanbridge"));
        // Nama tidak valid / id di luar roster dibuang sanitasi.
        names.insert("muse".to_string(), "X".to_string());
        names.insert("claude".to_string(), "   ".to_string());
        let clean = sanitize_account_names(&names, &legacy_builtin_ids());
        assert_eq!(clean.len(), 1); // grup pensiun, namanya ikut dibuang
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
        // Talk selalu disisipkan pertama (migrasi roster lama),
        // urutan tersimpan sesudahnya dipertahankan persis.
        assert_eq!(
            sanitize_builtin_ids(&["muse".into(), "muse".into(), "x".into()], false),
            ["talk", "muse"]
        );
        assert_eq!(
            sanitize_builtin_ids(&["grup".into(), "wanna".into(), "whatsapp".into()], true),
            ["talk", "wanna", "whatsapp"]
        );
        assert_eq!(
            sanitize_builtin_ids(&["wanna".into(), "talk".into()], true),
            ["talk", "wanna"]
        );
        assert_eq!(sanitize_builtin_ids(&[], false), fresh_builtin_ids());
        assert_eq!(sanitize_builtin_ids(&[], true), legacy_builtin_ids());
    }

    #[test]
    fn talk_config_validasi_mask_dan_fragment_sekali() {
        let (url, key) =
            validate_talk_config("https://abc.supabase.co/", "sb_publishable_1234567890").unwrap();
        assert_eq!(url, "https://abc.supabase.co");
        assert_eq!(key, "sb_publishable_1234567890");
        assert!(validate_talk_config("http://abc.supabase.co", "k").is_err());
        assert!(validate_talk_config("https://contoh.ai", "k").is_err());
        assert!(validate_talk_config("https://abc.supabase.co", "").is_err());
        assert!(validate_talk_config("https://abc.supabase.co", "ada spasi").is_err());
        // Secret/service_role tidak pernah masuk aplikasi.
        assert!(validate_talk_config("https://abc.supabase.co", "sb_secret_xyz").is_err());
        // Mask: hanya 4 karakter terakhir yang tampil.
        assert_eq!(mask_talk_key("sb_publishable_1234567890"), "••••••••7890");
        assert_eq!(mask_talk_key(""), "");
        // Fragment sekali pakai: key tidak tampil mentah di URL,
        // config belum lengkap -> halaman polos tanpa fragment.
        let launch = talk_launch_url("https://abc.supabase.co", "sb_publishable_1234567890", 4, 3, "en", &Default::default());
        assert!(launch.starts_with("http://tauri.localhost/talk/index.html#bywan-talk-config="));
        assert!(!launch.contains("sb_publishable"));
        // Config belum lengkap: tema app tetap dikirim lewat fragment.
        assert_eq!(
            talk_launch_url("", "", 2, 5, "id", &Default::default()),
            format!("{TALK_PAGE_URL}#themeStyle=2&theme=5&lang=id")
        );
        assert_eq!(
            talk_launch_url(DEFAULT_TALK_SUPABASE_URL, "", 0, 0, "id", &Default::default()),
            format!("{TALK_PAGE_URL}#themeStyle=0&theme=0&lang=id")
        );
        // Indeks tema di luar rentang disanitasi, bukan diteruskan mentah.
        assert_eq!(
            talk_launch_url("", "", 99, 99, "id", &Default::default()),
            format!("{TALK_PAGE_URL}#themeStyle=0&theme=0&lang=id")
        );
        // Riwayat shell tidak mencatat fragment config Talk;
        // fragment agent lain (Crosswalk) tidak disentuh.
        assert_eq!(history_url("talk", &launch), TALK_PAGE_URL);
        assert_eq!(
            history_url("crosswalk", "https://crosswalk.to/me#cw=bywanbridge"),
            "https://crosswalk.to/me#cw=bywanbridge"
        );
        assert_eq!(service_for_url(TALK_PAGE_URL), "talk");
        assert_eq!(sanitize_service("talk"), "talk");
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
    fn avatar_otomatis_manual_menang_dan_sanitasi() {
        let manual = "data:image/png;base64,iVBORw0=".to_string();
        let auto = AutoAvatarRecord {
            data_url: "data:image/webp;base64,UklGRg==".into(),
            hash: fnv1a64_hex("data:image/webp;base64,UklGRg=="),
            source: "dom".into(),
        };
        // Manual menimpa otomatis; hapus manual -> otomatis tampil;
        // tanpa keduanya -> None (ikon merek).
        assert_eq!(
            effective_avatar(Some(&manual), Some(&auto), true).as_deref(),
            Some(manual.as_str())
        );
        assert_eq!(
            effective_avatar(None, Some(&auto), true).as_deref(),
            Some(auto.data_url.as_str())
        );
        assert_eq!(effective_avatar(None, None, true), None);
        // Berbrand: otomatis tidak pernah tampil, manual tetap menang.
        assert_eq!(effective_avatar(None, Some(&auto), false), None);
        assert_eq!(
            effective_avatar(Some(&manual), Some(&auto), false).as_deref(),
            Some(manual.as_str())
        );
        // Aturan per layanan: Muse/custom boleh, brand lain tidak.
        let roster = legacy_builtin_accounts();
        for a in &roster {
            assert_eq!(
                auto_avatar_allowed(a),
                a.service == "muse",
                "{}",
                a.id
            );
        }
        // Sanitasi: id asing, data URL invalid, hash kotor dibuang;
        // source asing dinormalkan.
        let mut stored = std::collections::HashMap::new();
        stored.insert("muse".to_string(), auto.clone());
        stored.insert("hantu".to_string(), auto.clone());
        stored.insert(
            "claude".to_string(),
            AutoAvatarRecord {
                data_url: "https://contoh.ai/a.png".into(),
                hash: "abc".into(),
                source: "dom".into(),
            },
        );
        stored.insert(
            "gemini".to_string(),
            AutoAvatarRecord {
                source: "aneh".into(),
                ..auto.clone()
            },
        );
        // Sanitasi membuang auto-avatar agent berbrand lama
        // (claude/gemini) walau datanya valid; muse bertahan.
        let roster: Vec<Account> = legacy_builtin_accounts()
            .into_iter()
            .filter(|a| ["muse", "wanna", "claude", "gemini"].contains(&a.id.as_str()))
            .collect();
        let mut stored2 = stored.clone();
        stored2.insert("wanna".to_string(), auto.clone());
        let clean = sanitize_auto_avatars(&stored2, &roster);
        assert_eq!(clean.len(), 1);
        assert!(clean.contains_key("wanna"));
        assert!(
            sanitize_auto_avatars(&std::collections::HashMap::new(), &roster).is_empty()
        );
        // FNV-1a harus sama dengan init.js (vektor dikenal).
        assert_eq!(fnv1a64_hex(""), "cbf29ce484222325");
        assert_eq!(fnv1a64_hex("a"), "af63dc4c8601ec8c");
    }

    #[test]
    fn sinyal_avatar_chunk_dan_url() {
        let expected = "data:image/webp;base64,UklGRg==";
        let id = fnv1a64_hex(expected);
        let (a, b) = expected.split_at(10);
        let msg = |seq: usize, part: &str| {
            format!(
                "__BYWAN_AVATAR__{{\"kind\":\"chunk\",\"id\":\"{id}\",\"seq\":{seq},\"total\":2,\"source\":\"dom\",\"data\":\"{part}\"}}"
            )
        };
        let mut assembler = AvatarChunkAssembler::new(id.clone(), 2);
        // Tidak urut + dobel tetap terakit utuh.
        for message in [msg(1, b), msg(1, b), msg(0, a)] {
            match parse_avatar_message(&message) {
                Some(AvatarSignal::Chunk { seq, data, .. }) => {
                    if let Some(full) = assembler.push(seq, data) {
                        assert_eq!(full, expected);
                    }
                }
                other => panic!("sinyal chunk tidak terbaca: {other:?}"),
            }
        }
        // Chunk di luar batas / id kotor ditolak.
        assert!(parse_avatar_message(&msg(2, a)).is_none());
        assert!(parse_avatar_message(
            "__BYWAN_AVATAR__{\"kind\":\"chunk\",\"id\":\"xyz\",\"seq\":0,\"total\":1,\"data\":\"a\"}"
        )
        .is_none());
        assert!(parse_avatar_message("judul biasa").is_none());
        // URL fallback: hash harus cocok dengan URL-nya.
        let url = "https://cdn.contoh.ai/avatar.png?sig=rahasia";
        let ok = format!(
            "__BYWAN_AVATAR__{{\"kind\":\"url\",\"url\":\"{url}\",\"hash\":\"{}\",\"source\":\"favicon\"}}",
            fnv1a64_hex(url)
        );
        assert!(matches!(
            parse_avatar_message(&ok),
            Some(AvatarSignal::Url { source, .. }) if source == "favicon"
        ));
        let bad = format!(
            "__BYWAN_AVATAR__{{\"kind\":\"url\",\"url\":\"{url}\",\"hash\":\"{}\"}}",
            fnv1a64_hex("lain")
        );
        assert!(parse_avatar_message(&bad).is_none());
    }

    #[test]
    fn avatar_url_fallback_pagar_ssrf_dan_host_agent() {
        let account = "https://muse.ai";
        assert!(validate_auto_avatar_url("https://cdn.contoh.ai/a.png", account).is_some());
        assert!(validate_auto_avatar_url("https://8.8.8.8/a.png", account).is_some());
        // http, kredensial, port aneh, host lokal/privat ditolak.
        for bad in [
            "http://cdn.contoh.ai/a.png",
            "https://user:pass@cdn.contoh.ai/a.png",
            "https://cdn.contoh.ai:8443/a.png",
            "https://localhost/a.png",
            "https://app.local/a.png",
            "https://intranet/a.png",
            "https://127.0.0.1/a.png",
            "https://10.0.0.5/a.png",
            "https://192.168.1.1/a.png",
            "https://169.254.169.254/latest/meta-data",
            "https://[::1]/a.png",
            "https://[fd00::1]/a.png",
            "javascript:alert(1)",
        ] {
            assert!(
                validate_auto_avatar_url(bad, account).is_none(),
                "harusnya ditolak: {bad}"
            );
        }
        // Agent custom lokal boleh mengambil dari localhost-nya sendiri.
        assert!(validate_auto_avatar_url(
            "http://localhost:3000/avatar.png",
            "http://localhost:3000"
        )
        .is_some());
        // Host halaman: agent sendiri + subdomain saja.
        assert!(host_matches_account("https://muse.ai/chat", account));
        assert!(host_matches_account("https://app.muse.ai/chat", account));
        assert!(host_matches_account("https://www.muse.ai/", account));
        assert!(!host_matches_account("https://contoh.ai/", account));
        assert!(!host_matches_account("https://muse.ai.contoh.ai/", account));
        assert!(!host_matches_account("about:blank", account));
    }

    #[test]
    fn avatar_fetch_validasi_magic_dimensi_ukuran() {
        // PNG 256x256 (header saja cukup untuk probe).
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        png.extend_from_slice(&[0, 0, 0, 13]);
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&256u32.to_be_bytes());
        png.extend_from_slice(&256u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        let data_url = fetched_avatar_data_url(&png).unwrap();
        assert!(data_url.starts_with("data:image/png;base64,iVBOR"));
        // Dimensi bom dekompresi ditolak dari header.
        let mut huge = png.clone();
        huge[16..20].copy_from_slice(&10000u32.to_be_bytes());
        assert!(fetched_avatar_data_url(&huge).is_err());
        // SVG/GIF/HTML bukan raster yang diterima.
        assert!(fetched_avatar_data_url(b"<svg xmlns='x'></svg>").is_err());
        assert!(fetched_avatar_data_url(b"GIF89a....").is_err());
        assert!(fetched_avatar_data_url(&[]).is_err());
        let big = vec![0u8; MAX_AUTO_AVATAR_FETCH_BYTES + 1];
        assert!(fetched_avatar_data_url(&big).is_err());
        // JPEG SOF0 128x64 dan WebP VP8X 200x200 terbaca dimensinya.
        let jpeg = [
            0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00,
            0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0xff, 0xc0, 0x00, 0x11, 0x08, 0x00, 0x40, 0x00,
            0x80, 0x03,
        ];
        assert_eq!(probe_raster_image(&jpeg), Some(("image/jpeg", 128, 64)));
        let mut webp = b"RIFF\x1a\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x00\x00\x00\x00".to_vec();
        webp.extend_from_slice(&[199, 0, 0, 199, 0, 0]);
        assert_eq!(probe_raster_image(&webp), Some(("image/webp", 200, 200)));
    }

    #[test]
    fn memory_saver_one_active_renderer() {
        let idle = vec![
            ("a".to_string(), 9999),
            ("b".to_string(), 600),
            ("c".to_string(), 900),
            ("d".to_string(), 120),
            ("e".to_string(), 800),
            ("f".to_string(), 30),
        ];
        // a aktif; b,c,d semua lewat grace (termasuk yang terakhir
        // dipakai); e unduh, f masih grace -> b,c,d saja.
        assert_eq!(
            memory_saver_candidates("a", &idle, &["e".to_string()]),
            vec!["b".to_string(), "c".to_string(), "d".to_string()]
        );
        assert!(minimized_unload_due(300, false));
        assert!(!minimized_unload_due(299, false));
        assert!(!minimized_unload_due(9999, true));
    }

    #[test]
    fn popup_about_blank_tetap_di_app() {
        assert_eq!(url_action("about"), UrlAction::InApp);
        assert!(should_open_external(true, "https://example.com/x", "https://muse.ai"));
        assert!(!should_open_external(false, "https://example.com/x", "https://muse.ai"));
        assert!(!should_open_external(true, "https://app.muse.ai/x", "https://muse.ai"));
        assert!(!should_open_external(true, "https://accounts.google.com/o/oauth2", "https://muse.ai"));
        assert!(!should_open_external(true, "mailto:a@b.c", "https://muse.ai"));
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
