// Script suntikan halaman agent: pendengar notifikasi + shortcut Ctrl.
// Halaman remote tidak diberi API Tauri; sinyal dikirim lewat perubahan
// judul dokumen sesaat yang dibaca Rust (on_document_title_changed),
// lalu judul asli dikembalikan. Isi percakapan tidak dibaca: hanya
// judul/isi yang situs berikan ke Notification API, angka badge judul,
// atau sinyal aria-live generik tanpa isi.
(() => {
  if (window.__bywanAgentInstalled) return;
  window.__bywanAgentInstalled = true;
  const NOTIFY = '__BYWAN_NOTIFY__';
  const SHORTCUT = '__BYWAN_SHORTCUT__';
  let restoring = false;
  const signal = (prefix, payload) => {
    try {
      const original = document.title;
      restoring = true;
      document.title = prefix + JSON.stringify(payload);
      setTimeout(() => { document.title = original; restoring = false; }, 0);
    } catch (e) { /* diam */ }
  };

  // Notification API situs ditekan, app yang menampilkan pop-out/titik.
  try {
    class BywanNotification extends EventTarget {
      constructor(title, options) {
        super();
        this.title = String(title == null ? '' : title);
        this.body = options && options.body ? String(options.body) : '';
        this.tag = options && options.tag ? String(options.tag) : '';
        this.onclick = null; this.onclose = null;
        this.onerror = null; this.onshow = null;
        signal(NOTIFY, { kind: 'notification', title: this.title, body: this.body });
      }
      close() { if (this.onclose) { try { this.onclose(new Event('close')); } catch (e) {} } }
      static get permission() { return 'granted'; }
      static requestPermission(callback) {
        const result = Promise.resolve('granted');
        if (typeof callback === 'function') result.then(callback);
        return result;
      }
    }
    Object.defineProperty(window, 'Notification', {
      value: BywanNotification, writable: true, configurable: true,
    });
  } catch (e) { /* halaman mengunci Notification, sinyal lain tetap jalan */ }

  try {
    if (window.ServiceWorkerRegistration
        && ServiceWorkerRegistration.prototype.showNotification) {
      ServiceWorkerRegistration.prototype.showNotification = function (title, options) {
        signal(NOTIFY, {
          kind: 'notification',
          title: String(title == null ? '' : title),
          body: options && options.body ? String(options.body) : '',
        });
        return Promise.resolve();
      };
    }
  } catch (e) { /* diam */ }

  const parseTitleBadge = (title) => {
    const text = String(title || '');
    const hit = text.match(/\(\s*(\d{1,4})\+?\s*\)/) || text.match(/\[\s*(\d{1,4})\+?\s*\]/);
    return {
      count: hit ? Number(hit[1]) || 0 : 0,
      marked: /^\s*[●•·*]\s/.test(text) || /^\s*[●•]\s*$/.test(text),
    };
  };
  let lastCount = 0;
  let lastTitleCheckAt = 0;
  let lastMarked = false;
  const checkTitle = () => {
    const nowMs = Date.now();
    if (nowMs - lastTitleCheckAt < 250) return;
    lastTitleCheckAt = nowMs;
    if (restoring || document.title.startsWith(NOTIFY)
        || document.title.startsWith(SHORTCUT)) return;
    const badge = parseTitleBadge(document.title);
    if (badge.count > lastCount || (badge.marked && !lastMarked)) {
      signal(NOTIFY, { kind: 'badge', count: badge.count, marked: badge.marked });
    } else if (badge.count === 0 && !badge.marked && (lastCount > 0 || lastMarked)) {
      signal(NOTIFY, { kind: 'badge-clear' });
    }
    lastCount = badge.count;
    lastMarked = badge.marked;
  };
  try {
    const observer = new MutationObserver(checkTitle);
    const titleEl = document.querySelector('title');
    if (titleEl) observer.observe(titleEl, { childList: true, characterData: true, subtree: true });
    if (document.head) observer.observe(document.head, { childList: true });
    checkTitle();
  } catch (e) { /* diam */ }

  let lastLiveAt = 0;
  try {
    const liveObserver = new MutationObserver((mutations) => {
      if (!document.hidden) return;
      const now = Date.now();
      if (now - lastLiveAt < 15000) return;
      for (const mutation of mutations) {
        const node = mutation.target.nodeType === 1
          ? mutation.target : mutation.target.parentElement;
        if (!node || !node.closest) continue;
        const live = node.closest('[aria-live="polite"], [aria-live="assertive"], [role="status"], [role="alert"]');
        if (live && live.textContent && live.textContent.trim()) {
          lastLiveAt = now;
          signal(NOTIFY, { kind: 'live' });
          return;
        }
      }
    });
    if (document.body) {
      liveObserver.observe(document.body, { childList: true, subtree: true, characterData: true });
    }
  } catch (e) { /* diam */ }

  // Shortcut app: Ctrl+1..9 tab, Ctrl+, Pengaturan, Ctrl +/-/0 zoom.
  window.addEventListener('keydown', (event) => {
    if (!event.ctrlKey || event.altKey || event.metaKey) return;
    const key = event.key;
    if (key === ',' || /^[1-9]$/.test(key) || key === '=' || key === '+'
        || key === '-' || key === '0') {
      event.preventDefault();
      event.stopPropagation();
      signal(SHORTCUT, { key });
    }
  }, true);
})();
