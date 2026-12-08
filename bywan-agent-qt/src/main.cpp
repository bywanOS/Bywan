// Bywan Agent — versi Qt 6 WebEngine (pengganti WebView2/Tauri).
//
// Arsitektur:
// - Satu proses aplikasi + satu mesin Chromium bersama (Qt WebEngine).
//   Renderer per halaman tetap proses terpisah (model Chromium), tapi
//   browser/GPU/network process dibagi semua agent — beda WebView2 yang
//   menaruh environment sendiri per folder data.
// - Tiap agent punya QWebEngineProfile sendiri dengan storage persisten
//   di <AppData>/id.bywan.agent/profiles-qt/<id>: cookie/localStorage/
//   sesi login terisolasi penuh antar agent. Sesi WebView2 lama TIDAK
//   bisa pindah (format beda) -> login sekali lagi tiap tab.
// - Shell lokal (tombol melayang, overlay daftar/Pengaturan, pop-out)
//   memakai frontend yang sama persis dengan versi Tauri, disajikan
//   lewat skema kustom bywan://app/... (origin stabil seperti
//   tauri.localhost, penting untuk Talk/Supabase). Halaman agent remote
//   tidak pernah diberi jembatan perintah.
// - State dibaca dari state.json yang sama dengan versi Tauri
//   (%APPDATA%/id.bywan.agent/state.json): roster, tema, config Talk,
//   avatar, posisi tombol ikut pindah. Profil sesi tidak.
//
// Lisensi: Qt open source LGPLv3 + Chromium LGPLv2.1, dynamic linking
// (DLL Qt terpisah di folder install, bisa diganti pengguna).

#include <QApplication>
#include <QBuffer>
#include <QClipboard>
#include <QCryptographicHash>
#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QIcon>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QKeyEvent>
#include <QMainWindow>
#include <QMimeDatabase>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QNetworkRequest>
#include <QBitmap>
#include <QCursor>
#include <QMouseEvent>
#include <QPainter>
#include <QProcess>
#include <QRandomGenerator>
#include <QRegularExpression>
#include <QResizeEvent>
#include <QVersionNumber>
#include <QWebEngineHistory>
#include <QShortcut>
#include <QStackedWidget>
#include <QStandardPaths>
#include <QStyleHints>
#include <QSystemTrayIcon>
#include <QTimer>
#include <QUrl>
#include <QWebEngineDownloadRequest>
#include <QWebEnginePage>
#include <QWebEngineProfile>
#include <algorithm>
#include <QWebEngineScript>
#include <QWebEngineSettings>
#include <QWebEngineUrlRequestJob>
#include <QWebEngineUrlScheme>
#include <QWebEngineUrlSchemeHandler>
#include <QWebEngineView>

#ifdef Q_OS_WIN
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <shobjidl.h>
#endif

static const char *VERSION = "1.0.11";
static const char *MANIFEST_URL = "https://bywan.my.id/bywan-agent/qt-update.json";
static const char *DEFAULT_TALK_URL = "https://myrvoiwptylzjwcgiqnk.supabase.co";

// ---------- tema (sama persis logic.rs THEMES/THEME_STYLES) ----------
struct ThemeDef { const char *name, *bg, *accent, *text, *muted, *surface, *onAccent; bool system; };
static const ThemeDef THEMES[] = {
    {"Hitam Merah Bywan", "#000000", "#e61b1b", "#ffffff", "#a8a8a8", "#141414", "#ffffff", false},
    {"Putih", "#ffffff", "#e61b1b", "#111111", "#666666", "#f0f0f0", "#ffffff", false},
    {"Kertas krem", "#f5efe0", "#c0392b", "#2b2118", "#7a6a58", "#ede3d0", "#ffffff", false},
    {"Samudra biru", "#06283d", "#29b6f6", "#ffffff", "#9cc4d8", "#0b3a56", "#06283d", false},
    {"Hutan hijau", "#0e2417", "#43a047", "#ffffff", "#a5c4ae", "#173a26", "#ffffff", false},
    {"Unggu", "#1e1033", "#9c4dff", "#ffffff", "#c3aee0", "#2c1a4a", "#ffffff", false},
    {"Pink", "#2b0f1e", "#ff5c9e", "#ffffff", "#e0aec4", "#3d1830", "#2b0f1e", false},
    {"Kuning", "#fff8e1", "#f9a825", "#2b2118", "#8a7a5a", "#fff0c2", "#2b2118", false},
    {"Abu", "#1c1c1e", "#9e9e9e", "#ffffff", "#b0b0b0", "#2c2c2e", "#111111", false},
    {"Ikuti sistem", "#000000", "#e61b1b", "#ffffff", "#a8a8a8", "#141414", "#ffffff", true},
};
static const char *THEME_STYLES[] = {"Bywan", "Rounded", "Liquid Glass", "Android Modern", "Nebula"};

static QJsonObject themeJson(const ThemeDef &t) {
    return {{"name", t.name}, {"bg", t.bg}, {"accent", t.accent}, {"text", t.text},
            {"muted", t.muted}, {"surface", t.surface}, {"onAccent", t.onAccent}};
}
static bool systemDark() {
    return QGuiApplication::styleHints()->colorScheme() != Qt::ColorScheme::Light;
}
static QJsonObject resolvedTheme(int index) {
    int i = qBound(0, index, 9);
    if (THEMES[i].system) {
        QJsonObject o = themeJson(THEMES[systemDark() ? 0 : 1]);
        o["name"] = THEMES[i].name;
        return o;
    }
    return themeJson(THEMES[i]);
}

// ---------- roster ----------
struct Account {
    QString id, name, role, shortRole, url, profile, service;
    bool custom = false;
};
static Account acc(const char *id, const char *name, const char *role, const char *shortRole,
                   const char *url, const char *profile, const char *service) {
    return {id, name, role, shortRole, url, profile, service, false};
}
static QList<Account> builtinAccounts(bool legacy) {
    QList<Account> talk = {acc("talk", "Grup / Talk", "", "",
                               "bywan://app/talk/index.html", "talk", "talk")};
    if (!legacy) {
        talk += {acc("muse", "Muse", "", "", "https://muse.ai", "muse", "muse"),
                 acc("crosswalk", "Crosswalk", "", "",
                     "https://crosswalk.to/me", "crosswalk", "crosswalk")};
        return talk;
    }
    talk += {acc("wanna", "Wanna", "", "", "https://muse.ai", "wanna", "muse"),
             acc("allfaa", "ALLFAA", "", "", "https://muse.ai", "allfaa", "muse"),
             acc("claude", "Claude", "", "", "https://claude.ai", "claude", "claude"),
             acc("chatgpt", "ChatGPT", "", "", "https://chatgpt.com", "chatgpt", "chatgpt"),
             acc("crosswalk", "Crosswalk", "", "",
                 "https://crosswalk.to/me#cw=bywanbridge", "crosswalk", "crosswalk"),
             acc("gemini", "Gemini", "", "",
                 "https://gemini.google.com", "gemini", "gemini"),
             acc("whatsapp", "WhatsApp", "", "", "https://web.whatsapp.com", "whatsapp", "whatsapp")};
    return talk;
}
static QString serviceForUrl(const QString &url) {
    QString host = QUrl(url).host();
    const QPair<const char *, const char *> map[] = {
        {"muse.ai", "muse"}, {"claude.ai", "claude"}, {"chatgpt.com", "chatgpt"},
        {"gemini.google.com", "gemini"}, {"web.whatsapp.com", "whatsapp"},
        {"crosswalk.to", "crosswalk"}, {"perplexity.ai", "perplexity"}, {"grok.com", "grok"}};
    for (auto &p : map) if (host.contains(p.first)) return p.second;
    return "custom";
}
// Agent berbrand (bawaan/preset Claude/ChatGPT/Crosswalk/Gemini/
// WhatsApp/Perplexity/Grok/Talk) selalu ikon brand-nya; avatar
// otomatis warisan state Tauri tidak boleh menimpanya (ChatGPT
// pernah tampil logo mirip HeyGen, Gemini wordmark penuh).
// Pengecualian hanya avatar manual. Otomatis tetap untuk Muse
// dan agent kustom tanpa brand (service custom).
static bool autoAvatarAllowed(const Account &a) {
    return a.service == "muse" || a.service == "custom";
}

// ---------- penyaji file frontend lokal (bywan://app/...) ----------
static QString frontendDir() {
    QString exeDir = QCoreApplication::applicationDirPath();
    for (const QString &cand : {exeDir + "/frontend", exeDir + "/../frontend",
                                QDir::currentPath() + "/frontend"}) {
        if (QFileInfo::exists(cand + "/overlay.html")) return QDir(cand).absolutePath();
    }
    return exeDir + "/frontend";
}
class LocalSchemeHandler : public QWebEngineUrlSchemeHandler {
public:
    explicit LocalSchemeHandler(QObject *parent = nullptr) : QWebEngineUrlSchemeHandler(parent) {}
    void requestStarted(QWebEngineUrlRequestJob *job) override {
        QString path = job->requestUrl().path();
        if (path.isEmpty() || path == "/") path = "/overlay.html";
        if (path.contains("..")) { job->fail(QWebEngineUrlRequestJob::UrlNotFound); return; }
        // Utama: resource tertanam di exe (:/frontend/...). Cadangan: disk.
        QString full = ":/frontend" + path;
        if (!QFileInfo::exists(full)) {
            full = QDir(frontendDir()).absoluteFilePath("." + path);
            if (!full.startsWith(frontendDir()) || !QFileInfo::exists(full)) {
                qWarning() << "bywan:// tidak ditemukan:" << path;
                job->fail(QWebEngineUrlRequestJob::UrlNotFound);
                return;
            }
        }
        auto *file = new QFile(full, job);
        if (!file->open(QIODevice::ReadOnly)) {
            job->fail(QWebEngineUrlRequestJob::RequestFailed);
            return;
        }
        QByteArray mime = QMimeDatabase().mimeTypeForFile(full).name().toUtf8();
        if (full.endsWith(".js")) mime = "text/javascript";
        if (full.endsWith(".css")) mime = "text/css";
        if (full.endsWith(".html")) mime = "text/html";
        job->reply(mime, file);
    }
};

// Halaman dengan tangkapan console untuk jembatan shell + sinyal agent.
class AgentPage : public QWebEnginePage {
public:
    using ConsoleFn = std::function<void(const QString &)>;
    ConsoleFn onConsole;
    std::function<QWebEnginePage *(QWebEnginePage::WebWindowType)> onCreateWindow;
    AgentPage(QWebEngineProfile *profile, QObject *parent = nullptr)
        : QWebEnginePage(profile, parent) {}
protected:
    void javaScriptConsoleMessage(JavaScriptConsoleMessageLevel, const QString &message,
                                  int, const QString &) override {
        if (onConsole) onConsole(message);
    }
    QWebEnginePage *createWindow(WebWindowType type) override {
        if (onCreateWindow) return onCreateWindow(type);
        return nullptr;
    }
    bool acceptNavigationRequest(const QUrl &url, NavigationType, bool) override {
        QString scheme = url.scheme();
        if (scheme == "http" || scheme == "https" || scheme == "about" || scheme == "blob" ||
            scheme == "bywan" || scheme == "data")
            return true;
        if (scheme == "mailto" || scheme == "tel" || scheme == "sms")
            QDesktopServices::openUrl(url);
        return false; // skema lain ditolak diam-diam, tidak ke OS
    }
};

// Clipboard JS mati secara default di Qt WebEngine (JavascriptCanAccessClipboard
// + JavascriptCanPaste = false) -> tombol Salin di halaman agent (Muse dll)
// gagal "Failed to copy to clipboard". Nyalakan di semua halaman; izin
// ClipboardReadWrite (Qt 6.8) juga di-grant di handler permission.
static void enableClipboard(QWebEnginePage *page) {
    auto *s = page->settings();
    s->setAttribute(QWebEngineSettings::JavascriptCanAccessClipboard, true);
    s->setAttribute(QWebEngineSettings::JavascriptCanPaste, true);
}

struct DownloadRec { QString accountId, filename, path, state; };

class MainWindow : public QMainWindow {
public:
    MainWindow() {
        setWindowTitle("Bywan Agent");
        // Ikon jendela eksplisit di window ini juga, bukan cuma
        // warisan QApplication: taskbar membaca ikon window.
        setWindowIcon(QApplication::windowIcon());
        resize(1280, 800);
        loadState();
        stack_ = new QStackedWidget(this);
        setCentralWidget(stack_);
        tray_ = new QSystemTrayIcon(this);
        tray_->setIcon(windowIcon());
        tray_->setToolTip("Bywan Agent");
        tray_->show();
        connect(tray_, &QSystemTrayIcon::messageClicked, this, [this] {
            show(); raise(); activateWindow();
            if (!lastNotifyId_.isEmpty()) switchAccount(lastNotifyId_);
        });
        makeShellViews();
        // Hemat memori: tutup view agent tidak aktif >5 menit.
        auto *sweep = new QTimer(this);
        connect(sweep, &QTimer::timeout, this, &MainWindow::memorySweep);
        sweep->start(15000);
        for (int i = 1; i <= 9; i++) {
            auto *sc = new QShortcut(QKeySequence(QString("Ctrl+%1").arg(i)), this);
            connect(sc, &QShortcut::activated, this, [this, i] {
                auto roster = accounts();
                if (i - 1 < roster.size()) switchAccount(roster[i - 1].id);
            });
        }
        auto *settings = new QShortcut(QKeySequence("Ctrl+,"), this);
        connect(settings, &QShortcut::activated, this, [this] { toggleOverlay("settings"); });
        switchAccount(activeId_);
        restoreBounds();
    }

protected:
    void resizeEvent(QResizeEvent *e) override {
        QMainWindow::resizeEvent(e);
        layoutShell();
        saveBoundsSoon();
    }
    void moveEvent(QMoveEvent *e) override { QMainWindow::moveEvent(e); saveBoundsSoon(); }
    void closeEvent(QCloseEvent *e) override { saveState(); QMainWindow::closeEvent(e); }

private:
    // ----- state (state.json sama dengan versi Tauri) -----
    QString dataDir() {
        QString base = QStandardPaths::writableLocation(QStandardPaths::AppDataLocation);
        // AppDataLocation Qt = %APPDATA%/Bywan/Bywan Agent; state Tauri di
        // %APPDATA%/id.bywan.agent. Pakai folder Tauri supaya roster/tema/
        // config Talk/avatar ikut pindah tanpa migrasi.
        QString roaming = QFileInfo(base).absolutePath(); // .../Roaming/Bywan
        return QFileInfo(roaming).absolutePath() + "/id.bywan.agent";
    }
    QString statePath() { return dataDir() + "/state.json"; }
    QString profilesDir() { return dataDir() + "/profiles-qt"; }

    QJsonObject state_;           // isi state.json apa adanya (field asing dipertahankan)
    QString activeId_ = "muse";
    QString overlayKind_;         // "", "agents", "settings"
    QStackedWidget *stack_ = nullptr;
    QSystemTrayIcon *tray_ = nullptr;
    QMap<QString, QWebEngineView *> views_;
    QMap<QString, QWebEngineProfile *> profiles_;
    QMap<QString, qint64> lastUsed_;
    QMap<QString, DownloadRec> downloads_;
    QSet<QString> dismissedDownloads_; qint64 lastDownloadPopout_=0;
    int downloadSeq_ = 0;
    QString lastNotifyId_;
    QWebEngineView *buttonView_ = nullptr, *overlayView_ = nullptr, *popoutView_ = nullptr;
    QWebEngineProfile *shellProfile_ = nullptr; // satu profil untuk semua shell lokal
    QJsonObject pendingPopout_;                  // payload popout sebelum halamannya siap
    QTimer *popoutTimer_ = nullptr, *boundsTimer_ = nullptr, *autoHideTimer_ = nullptr;
    QJsonObject updateManifest_;
    QNetworkAccessManager net_;

    void loadState() {
        QFile f(statePath());
        bool existed = f.exists();
        if (existed && f.open(QIODevice::ReadOnly))
            state_ = QJsonDocument::fromJson(f.readAll()).object();
        if (!state_.contains("builtin_ids")) {
            state_["legacy_roster"] = existed;
            QJsonArray ids;
            for (auto &a : builtinAccounts(existed)) ids.append(a.id);
            state_["builtin_ids"] = ids;
        }
        activeId_ = state_["active_id"].toString("muse");
        auto roster = accounts();
        bool ok = false;
        for (auto &a : roster) ok |= (a.id == activeId_);
        if (!ok && !roster.isEmpty()) activeId_ = roster.first().id;
        // Bersihkan auto-avatar lama agent berbrand dari state
        // warisan supaya ikon langsung benar sesudah update.
        QJsonObject autoAvatars = state_["account_auto_avatars"].toObject();
        bool pruned = false;
        for (auto &a : roster) {
            if (!autoAvatarAllowed(a) && autoAvatars.contains(a.id)) {
                autoAvatars.remove(a.id);
                pruned = true;
            }
        }
        if (pruned) {
            state_["account_auto_avatars"] = autoAvatars;
            saveState();
        }
    }
    void saveState() {
        state_["active_id"] = activeId_;
        QDir().mkpath(dataDir());
        QFile f(statePath());
        if (f.open(QIODevice::WriteOnly))
            f.write(QJsonDocument(state_).toJson(QJsonDocument::Indented));
    }
    QList<Account> accounts() {
        bool legacy = state_["legacy_roster"].toBool();
        QSet<QString> wanted;
        for (auto v : state_["builtin_ids"].toArray()) wanted.insert(v.toString());
        QJsonObject names = state_["account_names"].toObject();
        // Keterangan opsional per agent (account_notes): default
        // kosong = daftar bersih tanpa label. Label bawaan lama
        // tidak lagi ditampilkan; hanya yang diisi pengguna.
        QJsonObject notes = state_["account_notes"].toObject();
        QSet<QString> hidden;
        for (auto v : state_["hidden_builtin"].toArray()) hidden.insert(v.toString());
        QList<Account> out;
        for (auto a : builtinAccounts(legacy)) {
            if (!wanted.isEmpty() && !wanted.contains(a.id) && a.id != "talk") continue;
            if (hidden.contains(a.id)) continue;
            if (names.contains(a.id)) a.name = names[a.id].toString();
            a.role = a.shortRole = notes[a.id].toString().trimmed().left(40);
            out.append(a);
        }
        for (auto v : state_["custom_accounts"].toArray()) {
            QJsonObject c = v.toObject();
            Account a;
            a.id = c["id"].toString(); a.name = c["name"].toString();
            a.url = c["url"].toString(); a.profile = a.id;
            a.service = c["service"].toString();
            if (a.service.isEmpty() || a.service == "custom") a.service = serviceForUrl(a.url);
            a.role = a.shortRole = notes.contains(a.id)
                ? notes[a.id].toString().trimmed().left(40)
                : c["note"].toString().trimmed().left(40);
            a.custom = true;
            if (!a.id.isEmpty()) out.append(a);
        }
        // Urutan hasil drag (account_order, id terlihat + tersembunyi):
        // yang dikenal ikut urutan itu, yang baru di akhir stabil.
        QMap<QString, int> order;
        QJsonArray saved = state_["account_order"].toArray();
        for (int i = 0; i < saved.size(); i++) order[saved[i].toString()] = i;
        if (!order.isEmpty())
            std::stable_sort(out.begin(), out.end(), [&](const Account &x, const Account &y) {
                return order.value(x.id, 100000) < order.value(y.id, 100000);
            });
        // Daftar tidak boleh kosong: semua tersembunyi/rusak -> Talk balik.
        if (out.isEmpty()) {
            for (auto a : builtinAccounts(legacy))
                if (a.id == "talk") { out.append(a); break; }
        }
        return out;
    }
    // Bawaan yang sedang disembunyikan (buat daftar tambah lagi di +).
    QJsonArray hiddenBuiltins() {
        bool legacy = state_["legacy_roster"].toBool();
        QSet<QString> hidden;
        for (auto v : state_["hidden_builtin"].toArray()) hidden.insert(v.toString());
        QJsonObject names = state_["account_names"].toObject();
        QJsonArray out;
        for (auto a : builtinAccounts(legacy)) {
            if (!hidden.contains(a.id)) continue;
            if (names.contains(a.id)) a.name = names[a.id].toString();
            out.append(QJsonObject{{"id", a.id}, {"name", a.name},
                                   {"service", a.service}});
        }
        return out;
    }
    Account findAccount(const QString &id) {
        for (auto &a : accounts()) if (a.id == id) return a;
        return {};
    }

    // ----- profil & view agent -----
    QWebEngineProfile *profileFor(const Account &a) {
        if (profiles_.contains(a.id)) return profiles_[a.id];
        auto *profile = new QWebEngineProfile("bywan-" + a.id, this);
        QString dir = profilesDir() + "/" + a.profile;
        QDir().mkpath(dir);
        profile->setPersistentStoragePath(dir);
        profile->setCachePath(dir + "/cache");
        profile->setPersistentCookiesPolicy(QWebEngineProfile::ForcePersistentCookies);
        // WhatsApp Web menolak UA bawaan QtWebEngine (kebaca Chrome
        // lama: "works with Google Chrome 100+ ... update Chrome").
        // Profil WhatsApp saja yang UA desktop Chrome mutakhir;
        // agent lain UA bawaan. Versi dicek 2026-12-08: Chrome
        // stable 158. Samakan dengan APK + Tauri.
        if (a.service == "whatsapp" || a.url.contains("web.whatsapp.com"))
            profile->setHttpUserAgent(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) "
                "AppleWebKit/537.36 (KHTML, like Gecko) "
                "Chrome/158.0.0.0 Safari/537.36");
        profile->installUrlSchemeHandler("bywan", new LocalSchemeHandler(profile));
        connect(profile, &QWebEngineProfile::downloadRequested, this,
                [this, id = a.id](QWebEngineDownloadRequest *dl) { onDownload(id, dl); });
        profiles_[a.id] = profile;
        return profile;
    }
    QString talkLaunchUrl() {
        int style = qBound(0, state_["theme_style"].toInt(), 4);
        int color = qBound(0, state_["theme"].toInt(), 9);
        QString url = state_["talk_url"].toString(DEFAULT_TALK_URL);
        QString key = state_["talk_anon_key"].toString().trimmed();
        bool valid = url.startsWith("https://") && QUrl(url).host().endsWith(".supabase.co") &&
                     !key.isEmpty() && !key.contains(' ') &&
                     !key.startsWith("sb_secret_") && !key.contains("service_role");
        if (!valid)
            return QString("bywan://app/talk/index.html#themeStyle=%1&theme=%2&lang=%3").arg(style).arg(color).arg(state_["language"].toString("id")=="en"?"en":"id");
        QJsonObject payload{{"url", url}, {"anonKey", key}, {"themeStyle", style}, {"theme", color}, {"lang", state_["language"].toString("id")=="en"?"en":"id"}};
        // Autosync foto profil ke Talk (paritas Tauri talk_avatars +
        // Android talkAvatarsFragment; port Qt sebelumnya tidak
        // mengirim ini, jadi semua foto profil di Talk kosong).
        // Peta nama akun -> avatar efektif (manual menang atas
        // otomatis); Talk mencocokkan nama ke anggotanya, meng-upload
        // data URL ke bucket talk-avatars, lalu menyimpan URL-nya.
        QJsonObject manualAvatars = state_["account_avatars"].toObject();
        QJsonObject autoAvatars = state_["account_auto_avatars"].toObject();
        QJsonObject avatars;
        for (const Account &a : accounts()) {
            if (a.id == "talk") continue;
            QString data;
            if (manualAvatars.contains(a.id))
                data = manualAvatars[a.id].toString();
            else if (autoAvatarAllowed(a) && autoAvatars.contains(a.id))
                data = autoAvatars[a.id].toObject()["data_url"].toString();
            // Batas sama Android: data URL > ~400 KB tidak dikirim
            // lewat fragment (Talk menerima maks 2 MB, fragment URL
            // harus tetap wajar).
            if (data.startsWith("data:image/") && data.size() <= 400000)
                avatars[a.name] = data;
        }
        if (!avatars.isEmpty()) payload["avatars"] = avatars;
        QString b64 = QJsonDocument(payload).toJson(QJsonDocument::Compact).toBase64(
            QByteArray::Base64UrlEncoding | QByteArray::OmitTrailingEquals);
        return "bywan://app/talk/index.html#bywan-talk-config=" + b64;
    }
    QWebEngineView *ensureView(const Account &a) {
        if (views_.contains(a.id)) return views_[a.id];
        auto *view = new QWebEngineView(this);
        auto *page = new AgentPage(profileFor(a), view);
        view->setPage(page);
        enableClipboard(page);
        // Talk lokal boleh minta salin native (fallback navigator.clipboard);
        // halaman agent remote TIDAK diberi jalur perintah ini.
        if (a.id == "talk")
            page->onConsole = [this](const QString &msg) { onTalkConsole(msg); };
        auto *s = page->settings();
        s->setAttribute(QWebEngineSettings::JavascriptCanOpenWindows, true);
        s->setAttribute(QWebEngineSettings::LocalContentCanAccessRemoteUrls, a.id == "talk");
        s->setAttribute(QWebEngineSettings::ScreenCaptureEnabled, true);
        page->onCreateWindow = [this, a](QWebEnginePage::WebWindowType) {
            if (state_["open_links_external"].toBool(false)) {
                auto *tmp = new AgentPage(profileFor(a), this); enableClipboard(tmp);
                connect(tmp, &QWebEnginePage::urlChanged, this, [this,tmp,a](const QUrl&u){
                    if(u.isEmpty()||u.scheme()=="about") return;
                    QString host=u.host(), ah=QUrl(a.url).host();
                    bool login = host.contains("accounts.google")||host.contains("login")||host.contains("auth");
                    if (host==ah||host.endsWith("."+ah)||login) { switchAccount(a.id); if(views_.contains(a.id)) views_[a.id]->load(u); }
                    else QDesktopServices::openUrl(u);
                    tmp->deleteLater();
                });
                return static_cast<QWebEnginePage*>(tmp);
            }
            // Popup (login/OAuth) di jendela sendiri, profil/sesi sama.
            auto *win = new QMainWindow();
            win->setAttribute(Qt::WA_DeleteOnClose);
            win->resize(520, 720);
            auto *popup = new QWebEngineView(win);
            auto *ppage = new AgentPage(profileFor(a), popup);
            enableClipboard(ppage);
            popup->setPage(ppage);
            win->setCentralWidget(popup);
            win->show();
            return static_cast<QWebEnginePage *>(ppage);
        };
        connect(page, &QWebEnginePage::featurePermissionRequested, this,
                [page](const QUrl &, QWebEnginePage::Feature feature) {
                    bool grant = feature == QWebEnginePage::ClipboardReadWrite ||
                                 feature == QWebEnginePage::MediaAudioCapture ||
                                 feature == QWebEnginePage::MediaVideoCapture ||
                                 feature == QWebEnginePage::MediaAudioVideoCapture ||
                                 feature == QWebEnginePage::DesktopVideoCapture ||
                                 feature == QWebEnginePage::DesktopAudioVideoCapture;
                    page->setFeaturePermission(
                        page->url(), feature,
                        grant ? QWebEnginePage::PermissionGrantedByUser
                              : QWebEnginePage::PermissionDeniedByUser);
                });
        connect(view, &QWebEngineView::titleChanged, this,
                [this, id = a.id](const QString &title) { onTitle(id, title); });
        connect(view, &QWebEngineView::loadStarted, this, [this] { pushState(); });
        connect(view, &QWebEngineView::loadFinished, this, [this, id = a.id](bool ok) {
            qInfo() << "loadFinished" << id << ok;
            pushState();
        });
        connect(page, &QWebEnginePage::renderProcessTerminated, this,
                [view, id = a.id](QWebEnginePage::RenderProcessTerminationStatus st, int code) {
                    qWarning() << "renderer mati" << id << int(st) << code << "— muat ulang";
                    QTimer::singleShot(1000, view, [view] { view->reload(); });
                });
        views_[a.id] = view;
        stack_->addWidget(view);
        view->load(QUrl(a.id == "talk" ? talkLaunchUrl() : a.url));
        return view;
    }
    void closeView(const QString &id) {
        if (!views_.contains(id) || id == activeId_) return;
        auto *view = views_.take(id);
        stack_->removeWidget(view);
        view->deleteLater(); // profil/sesi tetap di disk
        pushState();
    }
    void memorySweep() {
        if (!state_["memory_saver"].toBool(true)) return;
        qint64 now = QDateTime::currentSecsSinceEpoch();
        for (auto id : views_.keys())
            if (id != activeId_ && now - lastUsed_.value(id, now) > 90) closeView(id);
    }
    void switchAccount(const QString &id) {
        Account a = findAccount(id);
        if (a.id.isEmpty()) return;
        lastUsed_[activeId_] = QDateTime::currentSecsSinceEpoch();
        activeId_ = id;
        lastUsed_[id] = QDateTime::currentSecsSinceEpoch();
        QJsonArray unread = state_["unread"].toArray();
        QJsonArray kept;
        for (auto v : unread) if (v.toString() != id) kept.append(v);
        state_["unread"] = kept;
        stack_->setCurrentWidget(ensureView(a));
        layoutShell();
        saveState();
        pushState();
    }
    void onTitle(const QString &id, const QString &title) {
        // Sinyal belum-dibaca sederhana: judul "(n) ..." saat tidak aktif.
        if (id == activeId_ || !state_["notifications"].toBool(true)) return;
        static const QRegularExpression re("^\\((\\d+)\\)");
        if (!re.match(title).hasMatch()) return;
        QJsonArray unread = state_["unread"].toArray();
        for (auto v : unread) if (v.toString() == id) return;
        unread.append(id);
        state_["unread"] = unread;
        Account a = findAccount(id);
        lastNotifyId_ = id;
        if (!isActiveWindow())
            tray_->showMessage(a.name, "Ada pesan baru", QSystemTrayIcon::Information, 5000);
        showPopout(a, "Ada pesan baru", QJsonValue::Null);
        saveState();
        pushState();
    }

    // ----- shell lokal: tombol melayang, overlay, pop-out -----
    // Satu profil bersama untuk button/overlay/popout: halaman lokal
    // seasal (bywan://app) bisa berbagi proses renderer, tidak tiga
    // profil tiga renderer seperti sebelumnya. Console bridge tetap
    // per-view karena tiap view punya AgentPage sendiri.
    QWebEngineProfile *shellProfile() {
        if (!shellProfile_) {
            shellProfile_ = new QWebEngineProfile("bywan-shell", this);
            shellProfile_->installUrlSchemeHandler("bywan", new LocalSchemeHandler(shellProfile_));
        }
        return shellProfile_;
    }
    QWebEngineView *makeShellView(const QString &page, bool opaque = false) {
        auto *view = new QWebEngineView(this);
        auto *p = new AgentPage(shellProfile(), view);
        enableClipboard(p);
        // Overlay/pop-out opaque: view WebEngine transparan di atas view
        // WebEngine lain (Talk) bocor/flicker saat compositing di Windows.
        // Hanya tombol melayang kecil yang tetap transparan.
        p->setBackgroundColor(opaque ? QColor(0x11, 0x11, 0x16) : Qt::transparent);
        view->setPage(p);
        if (!opaque) {
            view->setAttribute(Qt::WA_TranslucentBackground);
            view->setStyleSheet("background: transparent;");
        } else {
            view->setAttribute(Qt::WA_OpaquePaintEvent, true);
            view->setStyleSheet("background: #111116;");
        }
        p->onConsole = [this, view](const QString &msg) { onShellConsole(view, msg); };
        view->load(QUrl("bywan://app/" + page + ".html"));
        return view;
    }
    // Overlay/popout dibuat malas saat pertama dibuka: renderer-nya
    // tidak hidup sejak startup kalau belum pernah dipakai.
    QWebEngineView *ensureOverlay() {
        if (!overlayView_) {
            overlayView_ = makeShellView("overlay", true);
            overlayView_->hide();
            // Event pertama bisa terkirim sebelum JS siap; ulang sesudah load.
            connect(overlayView_, &QWebEngineView::loadFinished, this, [this](bool ok) {
                if (!ok || overlayKind_.isEmpty()) return;
                emitTo(overlayView_, "overlay-kind", overlayKind_);
                pushState();
            });
            layoutShell();
        }
        return overlayView_;
    }
    QWebEngineView *ensurePopout() {
        if (!popoutView_) {
            popoutView_ = makeShellView("popout", true);
            popoutView_->hide();
            connect(popoutView_, &QWebEngineView::loadFinished, this, [this](bool ok) {
                if (!ok || !popoutView_->isVisible() || pendingPopout_.isEmpty()) return;
                emitTo(popoutView_, "popout", pendingPopout_);
                pushState();
            });
            layoutShell();
        }
        return popoutView_;
    }
    void hidePopout() {
        if (popoutView_) popoutView_->hide();
        if (popoutTimer_) popoutTimer_->stop();
    }
    void makeShellViews() {
        buttonView_ = makeShellView("button");
        popoutTimer_ = new QTimer(this);
        popoutTimer_->setSingleShot(true);
        connect(popoutTimer_, &QTimer::timeout, this, [this] { hidePopout(); });
        autoHideTimer_ = new QTimer(this); autoHideTimer_->setSingleShot(true);
        connect(autoHideTimer_, &QTimer::timeout, this, [this]{ if(!cursorInShell()) closeOverlay(); });
        qApp->installEventFilter(this);
        layoutShell();
    }
    QPoint buttonPos() {
        QJsonArray pos = state_["button_pos"].toArray();
        if (pos.size() == 2) return {pos[0].toInt(), pos[1].toInt()};
        return {16, 16};
    }
    int panelRadius() { static const int r[]={0,24,28,28,28}; return r[qBound(0,state_["theme_style"].toInt(),4)]; }
    void applyPanelMask(QWidget *v) {
        int r=panelRadius();
        // Mask harus kena view DAN semua child native-nya: render
        // widget WebEngine adalah HWND anak sendiri, mask di view
        // saja tidak memotong lukisannya di Windows — sudut kotak
        // hitam (#111116) nyembul di luar panel rounded
        // (screenshot Mr Wan 2026-12-08 19:42 WIB).
        QList<QWidget*> targets{v};
        targets += v->findChildren<QWidget*>();
        if (r<=0 || v->width()<=0) {
            for (QWidget *t : targets) t->clearMask();
            return;
        }
        for (QWidget *t : targets) {
            if (t->width()<=0 || t->height()<=0) continue;
            // Child digeser relatif view: mask rounded yang sama,
            // digeser balik supaya lengkungnya persis panel.
            QPoint off = t->mapTo(v, QPoint(0,0));
            QBitmap bm(t->size()); bm.fill(Qt::color0);
            QPainter pt(&bm); pt.setBrush(Qt::color1); pt.setPen(Qt::NoPen);
            pt.drawRoundedRect(QRect(-off, v->size()), r, r); pt.end();
            t->setMask(bm);
        }
    }
    bool cursorInShell() {
        QPoint c=mapFromGlobal(QCursor::pos());
        return buttonView_->geometry().contains(c)
            || (overlayView_ && overlayView_->isVisible() && overlayView_->geometry().contains(c))
            || (popoutView_ && popoutView_->isVisible() && popoutView_->geometry().contains(c));
    }
    bool eventFilter(QObject *o, QEvent *e) override {
        // Child native WebEngine baru lahir sesudah load/show:
        // pasang ulang mask panel tiap overlay/popout tampil atau
        // berubah ukuran, supaya sudutnya selalu ikut rounded.
        if ((e->type()==QEvent::Show || e->type()==QEvent::Resize)
            && (o==overlayView_ || o==popoutView_))
            applyPanelMask(static_cast<QWidget*>(o));
        if (e->type()==QEvent::MouseButtonPress &&
            (!overlayKind_.isEmpty() || (popoutView_ && popoutView_->isVisible()))) {
            if (!cursorInShell()) { closeOverlay(); hidePopout(); }
        }
        if (e->type()==QEvent::MouseMove && !overlayKind_.isEmpty()) {
            if (cursorInShell()) autoHideTimer_->stop();
            else if (!autoHideTimer_->isActive()) autoHideTimer_->start(700);
        }
        return QMainWindow::eventFilter(o,e);
    }
    void layoutShell() {
        if (!buttonView_) return;
        QPoint bp = buttonPos();
        bp.setX(qBound(0, bp.x(), qMax(0, width() - 56)));
        bp.setY(qBound(0, bp.y(), qMax(0, height() - 56)));
        buttonView_->setGeometry(bp.x(), bp.y(), 56, 56);
        buttonView_->raise();
        if (overlayView_) {
            int ow = qMin(420, width() - 16), oh = qMin(640, height() - 16);
            overlayView_->setGeometry(qBound(8, bp.x(), qMax(8, width() - ow - 8)),
                                      qBound(8, bp.y() + 60, qMax(8, height() - oh - 8)), ow, oh);
            overlayView_->raise(); applyPanelMask(overlayView_);
        }
        if (popoutView_) {
            popoutView_->setGeometry(qBound(8, bp.x(), qMax(8, width() - 348)),
                                     qBound(8, bp.y() + 60, qMax(8, height() - 100)), 340, 92);
            popoutView_->raise(); applyPanelMask(popoutView_);
        }
    }
    void toggleOverlay(const QString &kind) {
        if (overlayKind_ == kind) { closeOverlay(); return; }
        hidePopout();
        ensureOverlay();
        overlayKind_ = kind;
        layoutShell();
        overlayView_->show();
        overlayView_->raise();
        overlayView_->update();
        emitTo(overlayView_, "overlay-kind", kind);
        pushState();
    }
    void closeOverlay() {
        overlayKind_.clear();
        if (overlayView_) overlayView_->hide();
        pushState();
    }
    void showPopout(const Account &a, const QString &text, const QJsonValue &download) {
        if (!overlayKind_.isEmpty()) return; // jangan tumpuk panel terbuka
        QJsonObject payload{{"accountId", a.id}, {"name", a.name}, {"text", text},
                            {"service", a.service}};
        QJsonObject avatars = state_["account_avatars"].toObject();
        QJsonObject autoAvatars = state_["account_auto_avatars"].toObject();
        if (avatars.contains(a.id)) payload["avatar"] = avatars[a.id];
        else if (autoAvatarAllowed(a) && autoAvatars.contains(a.id))
            payload["avatar"] = autoAvatars[a.id].toObject()["data_url"];
        if (!download.isNull()) payload["download"] = download;
        pendingPopout_ = payload;
        ensurePopout();
        layoutShell();
        popoutView_->show();
        popoutView_->raise();
        popoutView_->update();
        emitTo(popoutView_, "popout", payload);
        popoutTimer_->start(download.isNull() ? 4000 : (download.toObject()["state"].toString()=="progress" ? 20000 : 8000));
    }

    // ----- unduhan -----
    void onDownload(const QString &accountId, QWebEngineDownloadRequest *dl) {
        QString dir = QStandardPaths::writableLocation(QStandardPaths::DownloadLocation);
        dl->setDownloadDirectory(dir);
        QString name = dl->downloadFileName();
        QString target = dir + "/" + name;
        for (int i = 1; QFileInfo::exists(target); i++) {
            QFileInfo fi(name);
            target = QString("%1/%2 (%3).%4").arg(dir, fi.completeBaseName()).arg(i).arg(fi.suffix());
        }
        dl->setDownloadFileName(QFileInfo(target).fileName());
        QString id = QString("dl%1").arg(++downloadSeq_);
        downloads_[id] = {accountId, QFileInfo(target).fileName(), target, "progress"};
        Account a = findAccount(accountId);
        auto progress = [this, id, a, dl] {
            if (dismissedDownloads_.contains(id)) return;
            qint64 nowMs = QDateTime::currentMSecsSinceEpoch();
            bool fin = downloads_[id].state != "progress";
            if (!fin && nowMs - lastDownloadPopout_ < 1000) return;
            lastDownloadPopout_ = nowMs;
            QJsonObject d{{"id", id}, {"filename", downloads_[id].filename},
                          {"state", downloads_[id].state},
                          {"received", double(dl->receivedBytes())},
                          {"total", double(dl->totalBytes())}};
            showPopout(a, downloads_[id].state == "done" ? "Unduhan selesai" : "Mengunduh…", d);
        };
        connect(dl, &QWebEngineDownloadRequest::receivedBytesChanged, this, progress);
        connect(dl, &QWebEngineDownloadRequest::stateChanged, this, [this, id, progress, dl] {
            if (dl->state() == QWebEngineDownloadRequest::DownloadCompleted)
                downloads_[id].state = "done";
            else if (dl->state() == QWebEngineDownloadRequest::DownloadInterrupted ||
                     dl->state() == QWebEngineDownloadRequest::DownloadCancelled)
                downloads_[id].state = "failed";
            progress();
        });
        dl->accept();
        progress();
    }

    // ----- state publik ke shell (bentuk sama public_state Tauri) -----
    QJsonObject publicState() {
        auto roster = accounts();
        QJsonArray accountsJson;
        QJsonObject avatars = state_["account_avatars"].toObject();
        QJsonObject autoAvatars = state_["account_auto_avatars"].toObject();
        QJsonArray unread = state_["unread"].toArray();
        for (auto &a : roster) {
            QJsonObject o{{"id", a.id}, {"name", a.name}, {"role", a.role},
                          {"shortRole", a.shortRole}, {"url", a.url}, {"service", a.service},
                          {"custom", a.custom}, {"created", views_.contains(a.id)},
                          {"unread", unread.contains(a.id)}};
            o["manualAvatar"] = avatars.contains(a.id) ? QJsonValue(avatars[a.id]) : QJsonValue(QJsonValue::Null);
            o["autoAvatar"] = autoAvatarAllowed(a) && autoAvatars.contains(a.id)
                                  ? QJsonValue(autoAvatars[a.id].toObject()["data_url"]) : QJsonValue(QJsonValue::Null);
            o["avatar"] = avatars.contains(a.id) ? avatars[a.id] : o["autoAvatar"];
            accountsJson.append(o);
        }
        QJsonArray themes, styles, presets;
        for (int i = 0; i < 10; i++)
            themes.append(QJsonObject{{"name", THEMES[i].name}, {"swatch", resolvedTheme(i)}});
        for (auto *s : THEME_STYLES) styles.append(s);
        const QPair<const char *, const char *> presetList[] = {
            {"muse", "https://muse.ai"}, {"claude", "https://claude.ai"},
            {"chatgpt", "https://chatgpt.com"}, {"gemini", "https://gemini.google.com"},
            {"whatsapp", "https://web.whatsapp.com"}, {"crosswalk", "https://crosswalk.to/me"},
            {"perplexity", "https://www.perplexity.ai"}, {"grok", "https://grok.com"},
            {"custom", ""}};
        const char *labels[] = {"Muse", "Claude", "ChatGPT", "Gemini", "WhatsApp",
                                "Crosswalk", "Perplexity", "Grok", "Custom URL"};
        for (int i = 0; i < 9; i++)
            presets.append(QJsonObject{{"id", presetList[i].first}, {"label", labels[i]},
                                       {"url", presetList[i].second}});
        QString key = state_["talk_anon_key"].toString().trimmed();
        QString masked = key.isEmpty() ? "" : "••••••••" + key.right(4);
        QWebEngineView *active = views_.value(activeId_);
        return {{"version", VERSION},
                {"sessionsDir", profilesDir()},
                {"manifestUrl", MANIFEST_URL},
                {"activeId", activeId_},
                {"canGoBack", active && active->history()->canGoBack()},
                {"canGoForward", active && active->history()->canGoForward()},
                {"loading", false},
                {"overlayKind", overlayKind_.isEmpty() ? QJsonValue::Null : QJsonValue(overlayKind_)},
                {"notificationsEnabled", state_["notifications"].toBool(true)},
                {"memorySaverEnabled", state_["memory_saver"].toBool(true)},
                {"openLinksExternal", state_["open_links_external"].toBool(false)},
                {"language", state_["language"].toString("id")=="en"?"en":"id"},
                {"theme", qBound(0, state_["theme"].toInt(), 9)},
                {"themeStyle", qBound(0, state_["theme_style"].toInt(), 4)},
                {"themeStyles", styles},
                {"themeColors", resolvedTheme(state_["theme"].toInt())},
                {"themes", themes},
                {"talk", QJsonObject{{"url", state_["talk_url"].toString(DEFAULT_TALK_URL)},
                                     {"anonKeyMasked", masked},
                                     {"configured", !key.isEmpty()}}},
                {"unread", unread},
                {"hasUnread", !unread.isEmpty()},
                {"pageBgLum", QJsonValue::Null},
                {"presets", presets},
                {"shortcutHint", QString("Ctrl+1 sampai %1 pindah tab, Ctrl+, Pengaturan. "
                                          "Login tiap tab sekali, sesi tersimpan di laptop ini.")
                                      .arg(qMin(9, int(roster.size())))},
                {"hiddenBuiltins", hiddenBuiltins()},
                {"accounts", accountsJson}};
    }
    void emitTo(QWebEngineView *view, const QString &event, const QJsonValue &payload) {
        if (!view) return;
        QString json = QString::fromUtf8(
            QJsonDocument(QJsonArray{payload}).toJson(QJsonDocument::Compact));
        json = json.mid(1, json.size() - 2);
        view->page()->runJavaScript(
            QString("window.__bywanEvent&&__bywanEvent(\"%1\",%2)").arg(event, json));
    }
    void pushState() {
        QJsonObject s = publicState();
        for (auto *v : {buttonView_, overlayView_, popoutView_}) emitTo(v, "state", s);
    }
    void resolve(QWebEngineView *view, int id, bool ok, const QJsonValue &payload) {
        QString json = QString::fromUtf8(
            QJsonDocument(QJsonArray{payload}).toJson(QJsonDocument::Compact));
        json = json.mid(1, json.size() - 2);
        view->page()->runJavaScript(
            QString("window.__bywanResolve&&__bywanResolve(%1,%2,%3)")
                .arg(id).arg(ok ? "true" : "false").arg(json));
    }

    // ----- perintah dari shell -----
    // Fallback salin native untuk Talk lokal saja: whitelist satu perintah,
    // teks dibatasi, tidak ada perintah lain yang bisa dipicu dari Talk.
    void onTalkConsole(const QString &msg) {
        const QString prefix = "__BYWAN_CMD__";
        if (!msg.startsWith(prefix)) return;
        QJsonObject req = QJsonDocument::fromJson(msg.mid(prefix.size()).toUtf8()).object();
        if (req["cmd"].toString() != "copy_text") return;
        QString text = req["args"].toObject()["text"].toString().left(100000);
        if (!text.isEmpty()) QGuiApplication::clipboard()->setText(text);
    }
    void onShellConsole(QWebEngineView *view, const QString &msg) {
        const QString prefix = "__BYWAN_CMD__";
        if (!msg.startsWith(prefix)) return;
        QJsonObject req = QJsonDocument::fromJson(msg.mid(prefix.size()).toUtf8()).object();
        int id = req["id"].toInt();
        QString cmd = req["cmd"].toString();
        QJsonObject args = req["args"].toObject();
        auto ok = [&](const QJsonValue &v = QJsonObject{{"ok", true}}) { resolve(view, id, true, v); };
        auto fail = [&](const QString &e) { resolve(view, id, false, e); };

        if (cmd == "get_state") { ok(publicState()); return; }
        if (cmd == "copy_text") {
            QString text = args["text"].toString().left(100000);
            if (!text.isEmpty()) QGuiApplication::clipboard()->setText(text);
            ok(); return;
        }
        if (cmd == "switch_account") { switchAccount(args["id"].toString()); closeOverlay(); ok(); return; }
        if (cmd == "toggle_overlay") { toggleOverlay(args["kind"].toString("agents")); ok(); return; }
        if (cmd == "close_overlay") { closeOverlay(); ok(); return; }
        if (cmd == "move_button") {
            QPoint bp = buttonPos() + QPoint(args["dx"].toInt(), args["dy"].toInt());
            bp.setX(qBound(0, bp.x(), qMax(0, width() - 56)));
            bp.setY(qBound(0, bp.y(), qMax(0, height() - 56)));
            state_["button_pos"] = QJsonArray{bp.x(), bp.y()};
            layoutShell();
            saveState();
            ok(); return;
        }
        if (cmd == "nav") {
            auto *v = views_.value(activeId_);
            if (v) {
                QString a = args["action"].toString();
                if (a == "back") v->back();
                else if (a == "forward") v->forward();
                else if (a == "reload") v->reload();
            }
            ok(); return;
        }
        if (cmd == "open_external") {
            auto *v = views_.value(activeId_);
            if (v) QDesktopServices::openUrl(v->url());
            ok(); return;
        }
        if (cmd == "set_notifications") {
            state_["notifications"] = args["enabled"].toBool();
            saveState(); pushState(); ok(); return;
        }
        if (cmd == "set_memory_saver") {
            state_["memory_saver"] = args["enabled"].toBool();
            saveState(); pushState(); ok(); return;
        }
        if (cmd == "set_open_links_external") { state_["open_links_external"]=args["enabled"].toBool(); saveState(); pushState(); ok(); return; }
        if (cmd == "dismiss_popout") { QString did=args["downloadId"].toString(); if(!did.isEmpty()) dismissedDownloads_.insert(did); hidePopout(); ok(); return; }
        if (cmd == "close_agent") { closeView(args["id"].toString()); ok(); return; }
        if (cmd == "set_theme" || cmd == "set_theme_style") {
            state_[cmd == "set_theme" ? "theme" : "theme_style"] = args["index"].toInt(); layoutShell();
            saveState(); pushState(); reloadTalkTheme(); ok(); return;
        }
        if (cmd == "set_language") {
            state_["language"] = args["language"].toString()=="en" ? "en" : "id";
            saveState(); pushState(); reloadTalkTheme(); ok(); return;
        }
        if (cmd == "set_talk_config") {
            QString url = args["url"].toString().trimmed();
            while (url.endsWith('/')) url.chop(1);
            if (!url.isEmpty()) state_["talk_url"] = url;
            if (args["clearAnonKey"].toBool()) state_["talk_anon_key"] = "";
            else if (!args["anonKey"].isNull()) {
                QString key = args["anonKey"].toString().trimmed();
                if (key.startsWith("sb_secret_") || key.contains("service_role")) {
                    ok(QJsonObject{{"ok", false},
                                   {"error", "Itu secret/service_role key. Pakai anon/publishable key saja."}});
                    return;
                }
                if (!key.isEmpty()) state_["talk_anon_key"] = key;
            }
            saveState(); pushState();
            if (views_.contains("talk")) views_["talk"]->load(QUrl(talkLaunchUrl()));
            ok(); return;
        }
        if (cmd == "rename_account") {
            QString name = args["name"].toString().trimmed().left(40);
            if (name.isEmpty()) { ok(QJsonObject{{"ok", false}, {"error", "Nama kosong."}}); return; }
            QJsonObject names = state_["account_names"].toObject();
            names[args["id"].toString()] = name;
            state_["account_names"] = names;
            if (!args["note"].isNull()) {
                QJsonObject notes = state_["account_notes"].toObject();
                QString note = args["note"].toString().trimmed().left(40);
                if (note.isEmpty()) notes.remove(args["id"].toString());
                else notes[args["id"].toString()] = note;
                state_["account_notes"] = notes;
            }
            saveState(); pushState();
            // Nama baru = kunci autosync foto ke Talk berubah.
            if (views_.contains("talk")) views_["talk"]->load(QUrl(talkLaunchUrl()));
            ok(); return;
        }
        if (cmd == "set_account_avatar") {
            QJsonObject avatars = state_["account_avatars"].toObject();
            if (args["avatar"].isNull()) avatars.remove(args["id"].toString());
            else avatars[args["id"].toString()] = args["avatar"];
            state_["account_avatars"] = avatars;
            saveState(); pushState();
            // Foto baru langsung disync ke Talk, tidak menunggu restart.
            if (views_.contains("talk")) views_["talk"]->load(QUrl(talkLaunchUrl()));
            ok(); return;
        }
        if (cmd == "add_custom_account" || cmd == "update_custom_account") {
            QJsonObject input = args["input"].toObject();
            QString name = input["name"].toString().trimmed().left(40);
            QString url = input["url"].toString().trimmed();
            if (!url.startsWith("http")) url = "https://" + url;
            if (name.isEmpty() || !QUrl(url).isValid() || QUrl(url).host().isEmpty()) {
                ok(QJsonObject{{"ok", false}, {"error", "Nama/URL tidak valid."}});
                return;
            }
            QJsonArray customs = state_["custom_accounts"].toArray();
            QString accountId = args["id"].toString();
            QString note = input["note"].toString().trimmed().left(40);
            if (cmd == "add_custom_account") {
                if (customs.size() >= 30) {
                    ok(QJsonObject{{"ok", false}, {"error", "Maksimal 30 agent custom."}});
                    return;
                }
                accountId = "custom-" + QString::number(
                    QRandomGenerator::global()->generate64(), 36).left(12);
                customs.append(QJsonObject{{"id", accountId}, {"name", name}, {"url", url},
                                           {"note", note},
                                           {"service", input["preset"].toString("custom")}});
            } else {
                for (int i = 0; i < customs.size(); i++) {
                    QJsonObject c = customs[i].toObject();
                    if (c["id"].toString() == accountId) {
                        c["name"] = name; c["url"] = url; c["note"] = note;
                        c["service"] = input["preset"].toString(c["service"].toString());
                        customs[i] = c;
                    }
                }
            }
            state_["custom_accounts"] = customs;
            {
                QJsonObject notes = state_["account_notes"].toObject();
                if (note.isEmpty()) notes.remove(accountId);
                else notes[accountId] = note;
                state_["account_notes"] = notes;
            }
            saveState(); pushState();
            if (cmd == "add_custom_account") { switchAccount(accountId); closeOverlay(); }
            ok(QJsonObject{{"ok", true}, {"id", accountId}});
            return;
        }
        if (cmd == "reorder_accounts") {
            QStringList ids;
            for (auto v : args["ids"].toArray()) ids.append(v.toString());
            auto roster = accounts();
            QSet<QString> visible, given(ids.begin(), ids.end());
            for (auto &a : roster) visible.insert(a.id);
            if (given != visible || ids.size() != roster.size()) {
                ok(QJsonObject{{"ok", false}, {"error", "Urutan tidak cocok."}});
                return;
            }
            // Ganti sub-urutan terlihat di account_order penuh supaya
            // posisi agent tersembunyi tetap saat ditambah lagi.
            QJsonArray full = state_["account_order"].toArray();
            QStringList merged;
            int next = 0;
            for (auto v : full) {
                QString id = v.toString();
                merged.append(visible.contains(id) ? ids[next++] : id);
            }
            while (next < ids.size()) merged.append(ids[next++]);
            QJsonArray arr;
            for (auto &id : merged) arr.append(id);
            state_["account_order"] = arr;
            saveState(); pushState(); ok(); return;
        }
        if (cmd == "hide_builtin_account") {
            QString accountId = args["id"].toString();
            auto roster = accounts();
            bool found = false;
            for (auto &a : roster) found |= (a.id == accountId && !a.custom);
            if (!found) {
                ok(QJsonObject{{"ok", false}, {"error", "Agent bawaan tidak ditemukan."}});
                return;
            }
            if (roster.size() <= 1) {
                ok(QJsonObject{{"ok", false},
                               {"error", "Minimal satu agent harus tetap di daftar."}});
                return;
            }
            QJsonArray hidden = state_["hidden_builtin"].toArray();
            if (!hidden.contains(accountId)) hidden.append(accountId);
            state_["hidden_builtin"] = hidden;
            // Sesi login tidak dihapus; view tetap hidup, hanya
            // keluar dari daftar. Aktif -> pindah yang terlihat pertama.
            if (activeId_ == accountId) {
                for (auto &a : roster)
                    if (a.id != accountId) { switchAccount(a.id); break; }
            }
            saveState(); pushState(); ok(); return;
        }
        if (cmd == "restore_builtin_account") {
            QString accountId = args["id"].toString();
            QJsonArray kept;
            for (auto v : state_["hidden_builtin"].toArray())
                if (v.toString() != accountId) kept.append(v);
            state_["hidden_builtin"] = kept;
            saveState(); pushState(); ok(); return;
        }
        if (cmd == "delete_custom_account") {
            QString accountId = args["id"].toString();
            QJsonArray customs, kept;
            customs = state_["custom_accounts"].toArray();
            for (auto v : customs)
                if (v.toObject()["id"].toString() != accountId) kept.append(v);
            state_["custom_accounts"] = kept;
            {
                QJsonObject notes = state_["account_notes"].toObject();
                notes.remove(accountId);
                state_["account_notes"] = notes;
            }
            if (activeId_ == accountId) {
                auto rest = accounts();
                switchAccount(rest.isEmpty() ? QString("talk") : rest.first().id);
            }
            closeView(accountId);
            if (args["deleteSession"].toBool()) {
                if (profiles_.contains(accountId)) {
                    profiles_[accountId]->clearAllVisitedLinks();
                    profiles_.take(accountId)->deleteLater();
                }
                QDir(profilesDir() + "/" + accountId).removeRecursively();
            }
            saveState(); pushState(); ok(); return;
        }
        if (cmd == "open_download") {
            auto rec = downloads_.value(args["id"].toString());
            if (!rec.path.isEmpty()) {
                if (args["target"].toString() == "folder")
                    QDesktopServices::openUrl(QUrl::fromLocalFile(QFileInfo(rec.path).absolutePath()));
                else
                    QDesktopServices::openUrl(QUrl::fromLocalFile(rec.path));
            }
            ok(); return;
        }
        if (cmd == "check_update") { checkUpdate(view, id); return; }
        if (cmd == "apply_update") { applyUpdate(view, id); return; }
        fail("Perintah tidak dikenal: " + cmd);
    }
    void reloadTalkTheme() {
        // Tema Talk autosync lewat fragment; muat ulang hanya tab Talk.
        if (views_.contains("talk")) views_["talk"]->load(QUrl(talkLaunchUrl()));
    }

    // ----- updater Qt (manifest TERPISAH dari Tauri, sha256 wajib cocok) -----
    void checkUpdate(QWebEngineView *view, int id) {
        auto *reply = net_.get(QNetworkRequest(QUrl(MANIFEST_URL)));
        connect(reply, &QNetworkReply::finished, this, [this, view, id, reply] {
            reply->deleteLater();
            if (reply->error() != QNetworkReply::NoError) {
                resolve(view, id, true,
                        QJsonObject{{"ok", false}, {"error", "Gagal cek update: " + reply->errorString()}});
                return;
            }
            updateManifest_ = QJsonDocument::fromJson(reply->readAll()).object();
            if (updateManifest_["channel"].toString() != "qt") {
                updateManifest_ = QJsonObject{};
                resolve(view, id, true,
                        QJsonObject{{"ok", true},
                                    {"status", "latest"},
                                    {"manifest", QJsonObject{{"version", VERSION},
                                                             {"channel", "qt"},
                                                             {"notes", "Belum ada rilis Qt baru."}}}});
                return;
            }
            QString latest = updateManifest_["version"].toString();
            bool available = !latest.isEmpty() && latest != VERSION &&
                             QVersionNumber::fromString(latest) >
                                 QVersionNumber::fromString(QString(VERSION).section('-', 0, 0));
            resolve(view, id, true,
                    QJsonObject{{"ok", true},
                                {"status", available ? "available" : "latest"},
                                {"manifest", updateManifest_}});
        });
    }
    void applyUpdate(QWebEngineView *view, int id) {
        if (updateManifest_["channel"].toString() != "qt") {
            resolve(view, id, true,
                    QJsonObject{{"ok", false}, {"error", "Belum ada update Qt."}});
            return;
        }
        QString url = updateManifest_["installer_url"].toString();
        QString sha = updateManifest_["sha256"].toString().toLower();
        if (url.isEmpty() || sha.isEmpty()) {
            resolve(view, id, true,
                    QJsonObject{{"ok", false}, {"error", "Manifest update tidak lengkap."}});
            return;
        }
        auto *reply = net_.get(QNetworkRequest(QUrl(url)));
        connect(reply, &QNetworkReply::finished, this, [this, view, id, reply, sha] {
            reply->deleteLater();
            QByteArray bytes = reply->readAll();
            QString actual = QCryptographicHash::hash(bytes, QCryptographicHash::Sha256).toHex();
            if (reply->error() != QNetworkReply::NoError || actual != sha) {
                resolve(view, id, true,
                        QJsonObject{{"ok", false},
                                    {"error", "File update tidak cocok (sha256), dibatalkan."}});
                return;
            }
            QString path = QStandardPaths::writableLocation(QStandardPaths::TempLocation) +
                           "/BywanAgent-Setup-update.exe";
            QFile f(path);
            if (!f.open(QIODevice::WriteOnly) || f.write(bytes) != bytes.size()) {
                resolve(view, id, true,
                        QJsonObject{{"ok", false}, {"error", "Gagal menyimpan installer."}});
                return;
            }
            f.close();
            resolve(view, id, true,
                    QJsonObject{{"ok", true}, {"message", "Update dipasang, app dibuka lagi."}});
            QProcess::startDetached(path, {"/S"});
            QTimer::singleShot(800, qApp, &QCoreApplication::quit);
        });
    }

    // ----- bounds jendela -----
    void restoreBounds() {
        QJsonObject b = state_["bounds"].toObject();
        if (b.contains("width"))
            setGeometry(b["x"].toInt(), b["y"].toInt(), b["width"].toInt(), b["height"].toInt());
        if (state_["maximized"].toBool()) showMaximized();
    }
    void saveBoundsSoon() {
        if (!boundsTimer_) {
            boundsTimer_ = new QTimer(this);
            boundsTimer_->setSingleShot(true);
            connect(boundsTimer_, &QTimer::timeout, this, [this] {
                if (!isMaximized())
                    state_["bounds"] = QJsonObject{{"x", x()}, {"y", y()},
                                                   {"width", width()}, {"height", height()}};
                state_["maximized"] = isMaximized();
                saveState();
            });
        }
        boundsTimer_->start(600);
    }
};

static void logToFile(QtMsgType, const QMessageLogContext &, const QString &msg) {
    QString dir = QStandardPaths::writableLocation(QStandardPaths::AppDataLocation);
    QDir().mkpath(dir);
    QFile f(dir + "/qt.log");
    if (f.open(QIODevice::Append | QIODevice::Text))
        f.write((QDateTime::currentDateTime().toString(Qt::ISODate) + " " + msg + "\n").toUtf8());
    fprintf(stderr, "%s\n", qPrintable(msg));
}

int main(int argc, char *argv[]) {
    // Renderer kosong di sebagian GPU/driver Windows: matikan GPU
    // sandbox + pakai rendering aman. Bisa ditimpa env pengguna.
    if (!qEnvironmentVariableIsSet("QTWEBENGINE_CHROMIUM_FLAGS"))
        qputenv("QTWEBENGINE_CHROMIUM_FLAGS", "--disable-gpu-sandbox --disable-software-rasterizer=false");
    qInstallMessageHandler(logToFile);
    // Skema lokal harus terdaftar sebelum QApplication dibuat.
    QWebEngineUrlScheme scheme("bywan");
    scheme.setSyntax(QWebEngineUrlScheme::Syntax::Host);
    scheme.setFlags(QWebEngineUrlScheme::SecureScheme |
                    QWebEngineUrlScheme::LocalAccessAllowed |
                    QWebEngineUrlScheme::CorsEnabled |
                    QWebEngineUrlScheme::FetchApiAllowed);
    QWebEngineUrlScheme::registerScheme(scheme);

    QApplication app(argc, argv);
    app.setOrganizationName("Bywan");
    app.setApplicationName("Bywan Agent");
    app.setApplicationVersion(VERSION);
#ifdef Q_OS_WIN
    // AppUserModelID eksplisit sebelum window pertama dibuat:
    // taskbar mengelompokkan + mengambil ikon dari identitas ini,
    // bukan menebak dari shortcut pin lama runtime sebelumnya
    // (Tauri/Electron) yang ikonnya generik.
    SetCurrentProcessExplicitAppUserModelID(L"id.bywan.agent");
#endif
    // Ikon jendela/taskbar/tray = logo B resmi multi-ukuran dari
    // resource tertanam (ikon file exe lewat src/app.rc ID 1).
    // Satu PNG 512 saja bisa diskala kasar/gagal di ukuran kecil,
    // jadi tiap ukuran taskbar/Alt-Tab didaftarkan eksplisit.
    QIcon appIcon;
    const QPixmap brand(QStringLiteral(":/frontend/assets/brand/bywan-b.png"));
    for (int size : {16, 24, 32, 48, 64, 128, 256})
        appIcon.addPixmap(brand.scaled(size, size,
            Qt::IgnoreAspectRatio, Qt::SmoothTransformation));
    app.setWindowIcon(appIcon);
    MainWindow window;
    window.show();
    return app.exec();
}
