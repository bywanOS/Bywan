// Script suntikan halaman agent: pendengar notifikasi, shortcut Ctrl,
// dan deteksi avatar agent dari halamannya sendiri.
// Halaman remote tidak diberi API Tauri; sinyal dikirim lewat perubahan
// judul dokumen sesaat yang dibaca Rust (on_document_title_changed),
// lalu judul asli dikembalikan. Isi percakapan tidak dibaca: hanya
// judul/isi yang situs berikan ke Notification API, angka badge judul,
// sinyal aria-live generik tanpa isi, dan gambar avatar agent itu
// sendiri (elemen avatar/profil, og:image, atau favicon halaman).
// Tidak ada cookie/token yang dikirim ke app; gambar avatar
// dikecilkan di halaman dan dikirim sebagai data URL terpotong-potong,
// atau URL gambarnya saja kalau konversi di halaman terhalang CORS
// (app mengambilnya tanpa cookie sesi).
(() => {
  if (window.__bywanAgentInstalled) return;
  window.__bywanAgentInstalled = true;
  const NOTIFY = '__BYWAN_NOTIFY__';
  const SHORTCUT = '__BYWAN_SHORTCUT__';
  const AVATAR = '__BYWAN_AVATAR__';
  let restoring = false;
  // Sinyal diantrikan satu-satu: data URL avatar datang sebagai
  // beberapa chunk judul, dan sinyal lain tidak boleh menyela di
  // tengahnya sampai judul asli kembali. Notifikasi/shortcut
  // menyalip antrean chunk avatar (perakit di Rust menerima chunk
  // tidak urut), supaya Ctrl+angka tidak menunggu avatar selesai.
  const signalQueue = [];
  let signalBusy = false;
  const pumpSignals = () => {
    if (signalBusy) return;
    const text = signalQueue.shift();
    if (text == null) return;
    signalBusy = true;
    try {
      const original = document.title;
      restoring = true;
      document.title = text;
      setTimeout(() => {
        // Hanya kembalikan kalau judul masih sinyal kita; kalau situs
        // sudah mengganti judulnya sendiri, jangan timpa judul situs.
        if (document.title === text) document.title = original;
        restoring = false;
        signalBusy = false;
        pumpSignals();
      }, 40);
    } catch (e) {
      restoring = false;
      signalBusy = false;
    }
  };
  const signal = (prefix, payload) => {
    if (signalQueue.length > 300) return;
    const text = prefix + JSON.stringify(payload);
    if (prefix === AVATAR) {
      signalQueue.push(text);
    } else {
      const firstAvatar = signalQueue.findIndex((item) => item.startsWith(AVATAR));
      if (firstAvatar === -1) signalQueue.push(text);
      else signalQueue.splice(firstAvatar, 0, text);
    }
    pumpSignals();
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
        || document.title.startsWith(SHORTCUT)
        || document.title.startsWith(AVATAR)
        || document.title.startsWith('__BYWAN_LINK__')) return;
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


  // --- Luminansi latar halaman -------------------------------------------
  // Hanya angka luminansi (0..1000) di titik kiri atas halaman, untuk
  // tint hitam/putih ikon tombol melayang. Tanpa isi halaman.
  let lastBgLum = -1;
  const samplePageBg = () => {
    try {
      let el = document.elementFromPoint(24, 24) || document.body;
      let rgb = null;
      while (el && el !== document.documentElement) {
        const bg = getComputedStyle(el).backgroundColor || '';
        const m = bg.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\)/);
        if (m && (m[4] === undefined || Number(m[4]) > 0.05)) {
          rgb = [Number(m[1]), Number(m[2]), Number(m[3])];
          break;
        }
        el = el.parentElement;
      }
      if (!rgb) {
        const bg = getComputedStyle(document.documentElement).backgroundColor || '';
        const m = bg.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
        rgb = m ? [Number(m[1]), Number(m[2]), Number(m[3])] : [0, 0, 0];
      }
      const lum = Math.round((0.2126 * rgb[0] + 0.7152 * rgb[1]
        + 0.0722 * rgb[2]) / 255 * 1000);
      if (Math.abs(lum - lastBgLum) > 60) {
        lastBgLum = lum;
        signal(NOTIFY, { kind: 'page-bg', lum });
      }
    } catch (e) { /* diam */ }
  };
  try {
    samplePageBg();
    setInterval(samplePageBg, 3000);
    new MutationObserver(samplePageBg).observe(document.documentElement,
      { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });
  } catch (e) { /* diam */ }

  // --- Avatar otomatis --------------------------------------------------
  // Hanya di webview agent utama (Rust menyuntikkan __bywanAvatarHost;
  // popup login tidak), frame teratas, dan host halaman adalah host
  // agent itu sendiri/subdomain-nya. Yang dibaca hanya gambar avatar:
  // elemen avatar/profil di DOM, og:image, favicon. Teks percakapan,
  // cookie, dan token tidak dibaca/dikirim. Gambar dikecilkan di sini
  // (canvas persegi maks 256px) dan dikirim sebagai chunk data URL;
  // kalau CORS menghalangi konversi, URL gambarnya yang dikirim dan
  // app mengambilnya tanpa cookie sesi. Avatar berubah -> terdeteksi
  // ulang lewat MutationObserver (throttle) + poll, dedupe hash.
  const avatarHost = typeof window.__bywanAvatarHost === 'string'
    ? window.__bywanAvatarHost.toLowerCase().replace(/^www\./, '') : '';
  let avatarTopFrame = false;
  try { avatarTopFrame = window.top === window.self; } catch (e) { avatarTopFrame = false; }
  if (avatarHost && avatarTopFrame) {
    const avatarHostMatches = () => {
      const host = location.hostname.toLowerCase().replace(/^www\./, '');
      return host === avatarHost || host.endsWith('.' + avatarHost);
    };
    // FNV-1a 64-bit, sama persis dengan logic.rs (id chunk + dedupe).
    const fnv1a64 = (text) => {
      let hash = 14695981039346656037n;
      const prime = 1099511628211n;
      const mask = (1n << 64n) - 1n;
      const bytes = typeof TextEncoder !== 'undefined'
        ? new TextEncoder().encode(text)
        : Array.from(text, (c) => c.charCodeAt(0) & 0xff);
      for (const byte of bytes) {
        hash ^= BigInt(byte);
        hash = (hash * prime) & mask;
      }
      return hash.toString(16).padStart(16, '0');
    };
    const resolveUrl = (value) => {
      try { return new URL(value, location.href).href; } catch (e) { return null; }
    };

    // Skor kandidat <img>: kata avatar/profil, posisi header/sidebar,
    // ukuran wajar avatar, persegi. Logo/emoji/banner dihukum/ditolak.
    const scoreImg = (img) => {
      const src = img.currentSrc || img.src || '';
      if (!/^(https?:|blob:|data:image\/(png|jpeg|webp|gif);)/i.test(src)) return null;
      const nw = img.naturalWidth || 0;
      const nh = img.naturalHeight || 0;
      if (!nw || !nh || Math.min(nw, nh) < 24) return null;
      const ratio = nw / nh;
      if (ratio < 0.5 || ratio > 2) return null;
      let rect = { width: 0, height: 0 };
      try { rect = img.getBoundingClientRect(); } catch (e) { /* diam */ }
      if (rect.width && (rect.width < 14 || rect.width > 400
          || rect.height < 14 || rect.height > 400)) return null;
      const attrs = (el) => (el && el.getAttribute
        ? [el.getAttribute('class'), el.getAttribute('id'),
          el.getAttribute('data-testid')].join(' ') : '');
      const holder = img.closest
        ? img.closest('button, a, [class*="avatar" i], [class*="profile" i]') : null;
      const hay = [img.alt || '', attrs(img), attrs(img.parentElement),
        attrs(holder),
        holder && holder.getAttribute ? (holder.getAttribute('aria-label') || '') : '',
        src.split('?')[0]].join(' ').toLowerCase();
      // Tolak ikon generik UI (jam/riwayat/jadwal/pengaturan/dll):
      // itu bukan avatar walau duduk di sidebar dan persegi.
      if (/clock|history|schedule|calendar|settings|gear|search|menu|home|star|heart|bell|plus|chevron|arrow|play|pause|mic|camera|send|attach|emoji|sticker|logo|brand|sprite|badge|favicon/.test(hay)) return null;
      // Wajib petunjuk avatar/profil/akun eksplisit; posisi+ukuran
      // saja tidak cukup (ikon sidebar generik lolos dari situ).
      if (!/avatar|profile|profil|photo|picture|user|account|akun|pengguna/.test(hay)) return null;
      let score = 0;
      if (/avatar/.test(hay)) score += 100;
      if (/profile|profil|photo|picture/.test(hay)) score += 70;
      if (/user|account|akun|pengguna/.test(hay)) score += 50;
      if (img.closest && img.closest('header, nav, aside, [role="banner"], [role="navigation"]')) score += 40;
      if (rect.width >= 20 && rect.width <= 128) score += 30;
      if (ratio >= 0.8 && ratio <= 1.25) score += 20;
      if (/logo|brand|emoji|sprite|badge/.test(hay)) score -= 70;
      if (/\bicon\b|favicon/.test(hay)) score -= 40;
      if (img.closest && img.closest('main, article, [role="main"]')
          && !/avatar|profile/.test(hay)) score -= 30;
      return score >= 90 ? { url: src, score } : null;
    };

    const collectDomCandidates = () => {
      const seen = new Set();
      const out = [];
      const add = (candidate) => {
        if (candidate && !seen.has(candidate.url)) {
          seen.add(candidate.url);
          out.push(candidate);
        }
      };
      // Tingkat 1: selector avatar/profil eksplisit (murah di DOM besar).
      try {
        document.querySelectorAll(
          'img[class*="avatar" i], img[alt*="avatar" i], img[src*="avatar" i],'
          + '[class*="avatar" i] img, [data-testid*="avatar" i] img,'
          + 'img[class*="profile" i], img[alt*="profile" i], [class*="profile" i] img,'
          + 'button[aria-label*="profile" i] img, button[aria-label*="account" i] img',
        ).forEach((img) => add(scoreImg(img)));
      } catch (e) { /* diam */ }
      // Avatar berupa background-image di div (bukan <img>).
      try {
        let checked = 0;
        document.querySelectorAll('[class*="avatar" i], [data-testid*="avatar" i]')
          .forEach((el) => {
            if (el.tagName === 'IMG' || checked >= 40) return;
            checked += 1;
            try {
              const rect = el.getBoundingClientRect();
              if (rect.width < 20 || rect.width > 160 || rect.height < 20 || rect.height > 160) return;
              const elHay = [el.getAttribute('class')||'', el.getAttribute('data-testid')||'', el.getAttribute('aria-label')||''].join(' ').toLowerCase();
              if (/clock|history|schedule|calendar|settings|gear|logo|icon/.test(elHay)) return;
              const bg = window.getComputedStyle(el).backgroundImage || '';
              const hit = bg.match(/url\(["']?([^"')]+)["']?\)/);
              const url = hit && resolveUrl(hit[1]);
              if (url && /^(https?:|data:image\/)/i.test(url)) {
                add({ url, score: 110 });
              }
            } catch (e) { /* diam */ }
          });
      } catch (e) { /* diam */ }
      // Tingkat 2: pindai semua <img> hanya kalau belum ada kandidat
      // meyakinkan (mis. avatar Muse di header tanpa kata "avatar").
      if (!out.some((c) => c.score >= 100)) {
        try {
          document.querySelectorAll('img').forEach((img) => add(scoreImg(img)));
        } catch (e) { /* diam */ }
      }
      out.sort((a, b) => b.score - a.score);
      return out.slice(0, 3);
    };

    const metaImage = () => {
      try {
        const meta = document.querySelector(
          'meta[property="og:image"], meta[name="twitter:image"],'
          + 'meta[property="twitter:image"]');
        const content = meta && meta.getAttribute('content');
        return content ? resolveUrl(content) : null;
      } catch (e) { return null; }
    };
    const faviconImage = () => {
      try {
        const links = Array.from(document.querySelectorAll(
          'link[rel~="icon"], link[rel="apple-touch-icon"],'
          + 'link[rel="apple-touch-icon-precomposed"]'));
        const scored = links.map((link) => {
          const sizes = (link.getAttribute('sizes') || '')
            .match(/(\d+)x(\d+)/g) || [];
          const size = sizes.reduce(
            (max, s) => Math.max(max, parseInt(s, 10) || 0), 0);
          const apple = /apple-touch-icon/.test(link.getAttribute('rel') || '');
          return { url: resolveUrl(link.getAttribute('href') || ''), size, apple };
        }).filter((item) => item.url);
        scored.sort((a, b) => (b.apple - a.apple) || (b.size - a.size));
        return scored.length ? scored[0].url : null;
      } catch (e) { return null; }
    };

    const rejectError = (message) => {
      const error = new Error(message);
      error.avatarReject = true;
      return error;
    };
    const loadImage = (src, crossOrigin) => new Promise((resolve, reject) => {
      const img = new Image();
      if (crossOrigin) img.crossOrigin = 'anonymous';
      img.onload = () => resolve(img);
      img.onerror = () => reject(new Error('gambar tidak termuat'));
      img.src = src;
    });
    // Potong tengah persegi, maks 256px, WebP (JPEG latar putih kalau
    // WebP tidak didukung), data URL tidak boleh lewat 512 KiB.
    const drawAvatar = (img, minRatio, maxRatio) => {
      const nw = img.naturalWidth || 0;
      const nh = img.naturalHeight || 0;
      if (!nw || !nh || Math.min(nw, nh) < 16) throw rejectError('terlalu kecil');
      const ratio = nw / nh;
      if (ratio < minRatio || ratio > maxRatio) throw rejectError('bukan persegi');
      const side = Math.min(nw, nh);
      const sizes = [...new Set([Math.min(256, side), 192, 128])];
      for (const size of sizes) {
        const canvas = document.createElement('canvas');
        canvas.width = size;
        canvas.height = size;
        const ctx = canvas.getContext('2d');
        ctx.drawImage(img, (nw - side) / 2, (nh - side) / 2, side, side,
          0, 0, size, size);
        let dataUrl = canvas.toDataURL('image/webp', 0.85);
        if (!dataUrl.startsWith('data:image/webp')) {
          ctx.globalCompositeOperation = 'destination-over';
          ctx.fillStyle = '#ffffff';
          ctx.fillRect(0, 0, size, size);
          dataUrl = canvas.toDataURL('image/jpeg', 0.85);
        }
        if (dataUrl.length <= 512 * 1024) return dataUrl;
      }
      throw rejectError('terlalu besar');
    };
    // Ambil gambar dalam sesi halaman ini: same-origin memakai sesi
    // (avatar sendiri memang butuh login), cross-origin TANPA cookie.
    const convertToAvatar = async (url, minRatio, maxRatio, force) => {
      if (url.startsWith('data:')) {
        return drawAvatar(await loadImage(url, false), minRatio, maxRatio);
      }
      let sameOrigin = false;
      try { sameOrigin = new URL(url).origin === location.origin; } catch (e) { /* diam */ }
      try {
        const response = await fetch(url, {
          credentials: sameOrigin ? 'include' : 'omit',
          cache: force ? 'no-cache' : 'default',
          headers: { accept: 'image/png,image/jpeg,image/webp,image/*' },
        });
        if (!response.ok) throw new Error('http ' + response.status);
        const blob = await response.blob();
        if (blob.size > 5 * 1024 * 1024) throw rejectError('sumber terlalu besar');
        if (blob.type && !blob.type.startsWith('image/')) {
          throw rejectError('bukan gambar');
        }
        const objectUrl = URL.createObjectURL(blob);
        try {
          return drawAvatar(await loadImage(objectUrl, false), minRatio, maxRatio);
        } finally {
          URL.revokeObjectURL(objectUrl);
        }
      } catch (error) {
        if (error && error.avatarReject) throw error;
        // Fetch terhalang CORS: <img crossorigin> kadang tetap diberi
        // ACAO. Kalau canvas tetap ter-taint, toDataURL melempar dan
        // pemanggil jatuh ke kirim-URL.
        const img = await loadImage(url, true);
        return drawAvatar(img, minRatio, maxRatio);
      }
    };

    let lastSentHash = '';
    let lastCandidateKey = '';
    let lastUrlFallback = { url: '', at: 0 };
    const sendAvatarData = (dataUrl, source) => {
      const hash = fnv1a64(dataUrl);
      if (hash === lastSentHash) return;
      lastSentHash = hash;
      const total = Math.ceil(dataUrl.length / 6000);
      for (let seq = 0; seq < total; seq += 1) {
        signal(AVATAR, {
          kind: 'chunk', id: hash, seq, total, source,
          data: dataUrl.slice(seq * 6000, (seq + 1) * 6000),
        });
      }
    };
    const sendAvatarUrl = (url, source) => {
      const localHttp = location.hostname === 'localhost'
        || location.hostname === '127.0.0.1';
      if (!/^https:/i.test(url) && !(localHttp && /^http:/i.test(url))) return;
      const now = Date.now();
      if (lastUrlFallback.url === url && now - lastUrlFallback.at < 600000) return;
      lastUrlFallback = { url, at: now };
      signal(AVATAR, { kind: 'url', url, hash: fnv1a64(url), source });
    };

    let avatarBusy = false;
    const checkAvatar = async (force) => {
      if (avatarBusy || !avatarHostMatches()) return;
      avatarBusy = true;
      try {
        const dom = collectDomCandidates();
        let og = dom.length ? null : metaImage();
        let favicon = dom.length ? null : faviconImage();
        const key = dom.length
          ? dom.map((c) => c.url).join('|')
          : (og || '') + '|' + (favicon || '');
        if (!key.replace(/\|/g, '')) return;
        if (!force && key === lastCandidateKey) return;
        lastCandidateKey = key;
        let corsBlocked = null;
        for (const candidate of dom) {
          try {
            const dataUrl = await convertToAvatar(candidate.url, 0.5, 2, force);
            sendAvatarData(dataUrl, 'dom');
            return;
          } catch (error) {
            if (error && error.avatarReject) continue;
            corsBlocked = candidate;
            break;
          }
        }
        if (corsBlocked) {
          sendAvatarUrl(corsBlocked.url, 'dom');
          return;
        }
        // Tanpa avatar DOM yang lolos: og:image (wajib nyaris persegi,
        // banner generik ditolak), lalu favicon.
        if (!og) og = metaImage();
        if (!favicon) favicon = faviconImage();
        if (og) {
          try {
            sendAvatarData(await convertToAvatar(og, 0.6, 1.67, force), 'og');
            return;
          } catch (error) {
            if (!(error && error.avatarReject)) {
              sendAvatarUrl(og, 'og');
              return;
            }
          }
        }
        if (favicon) {
          try {
            sendAvatarData(
              await convertToAvatar(favicon, 0.25, 4, force), 'favicon');
          } catch (error) {
            if (!(error && error.avatarReject)) sendAvatarUrl(favicon, 'favicon');
          }
        }
      } catch (e) { /* diam: avatar gagal tidak boleh mengganggu halaman */ } finally {
        avatarBusy = false;
      }
    };

    // Awal (SPA merender belakangan), perubahan DOM (throttle 10 dtk),
    // poll 30 dtk, dan revalidasi paksa tiap 5 menit untuk avatar yang
    // isinya berubah di URL yang sama (hash dedupe menahan kirim ulang).
    [800, 2500, 6000, 15000].forEach((delay) => {
      setTimeout(() => checkAvatar(false), delay);
    });
    let avatarTimer = null;
    const scheduleAvatarCheck = (delay) => {
      if (avatarTimer) return;
      avatarTimer = setTimeout(() => {
        avatarTimer = null;
        checkAvatar(false);
      }, delay);
    };
    const observeAvatar = () => {
      if (!document.body) return;
      try {
        new MutationObserver(() => scheduleAvatarCheck(10000))
          .observe(document.body, {
            childList: true, subtree: true,
            attributes: true, attributeFilter: ['src', 'class'],
          });
      } catch (e) { /* diam */ }
    };
    if (document.body) observeAvatar();
    else document.addEventListener('DOMContentLoaded', observeAvatar);
    let lastForceAt = Date.now();
    setInterval(() => {
      const force = Date.now() - lastForceAt >= 300000;
      if (force) lastForceAt = Date.now();
      checkAvatar(force);
    }, 30000);
    document.addEventListener('visibilitychange', () => {
      if (!document.hidden) scheduleAvatarCheck(1000);
    });
  }


  // --- Menu konteks link (klik kanan) ----------------------------------
  // Link http/https: menu sendiri Buka di browser eksternal / Buka
  // di app / Salin link. Aksi dikirim sinyal judul ke Rust; salin
  // dikerjakan di halaman. Ctrl/Cmd+klik link = browser eksternal.
  const LINK = '__BYWAN_LINK__';
  let linkMenu = null;
  const closeLinkMenu = () => { if (linkMenu) { linkMenu.remove(); linkMenu = null; } };
  const linkOf = (event) => {
    const a = event.target && event.target.closest
      ? event.target.closest('a[href]') : null;
    if (!a) return null;
    try {
      const url = new URL(a.href, location.href);
      return /^https?:$/.test(url.protocol) ? url.href : null;
    } catch (e) { return null; }
  };
  document.addEventListener('contextmenu', (event) => {
    const url = linkOf(event);
    closeLinkMenu();
    if (!url) return;
    event.preventDefault();
    event.stopPropagation();
    const menu = document.createElement('div');
    menu.setAttribute('role', 'menu');
    menu.style.cssText = 'position:fixed;z-index:2147483647;min-width:240px;'
      + 'background:#111;color:#fff;border:1px solid #333;'
      + 'box-shadow:0 12px 32px rgba(0,0,0,.45);padding:6px;'
      + 'font:14px system-ui,sans-serif';
    const head = document.createElement('div');
    head.textContent = url;
    head.style.cssText = 'padding:6px 10px;color:#aaa;font-size:12px;'
      + 'white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:320px';
    menu.append(head);
    const item = (label, action) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.textContent = label;
      btn.style.cssText = 'display:block;width:100%;text-align:left;'
        + 'background:none;border:0;color:#fff;padding:10px;cursor:pointer;'
        + 'font:inherit';
      btn.addEventListener('mouseenter', () => { btn.style.background = '#e10600'; });
      btn.addEventListener('mouseleave', () => { btn.style.background = 'none'; });
      btn.addEventListener('click', () => {
        closeLinkMenu();
        if (action === 'copy') {
          if (navigator.clipboard) navigator.clipboard.writeText(url).catch(() => {});
        } else {
          signal(LINK, { action, url });
        }
      });
      menu.append(btn);
    };
    item('Buka di browser eksternal', 'external');
    item('Buka di app', 'inapp');
    item('Salin link', 'copy');
    document.documentElement.append(menu);
    const rect = menu.getBoundingClientRect();
    menu.style.left = Math.min(event.clientX, innerWidth - rect.width - 8) + 'px';
    menu.style.top = Math.min(event.clientY, innerHeight - rect.height - 8) + 'px';
    linkMenu = menu;
  }, true);
  document.addEventListener('click', (event) => {
    if (linkMenu && !linkMenu.contains(event.target)) closeLinkMenu();
    const url = (event.ctrlKey || event.metaKey) ? linkOf(event) : null;
    if (url) {
      event.preventDefault();
      event.stopPropagation();
      signal(LINK, { action: 'external', url });
    }
  }, true);
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') closeLinkMenu();
  }, true);
  window.addEventListener('scroll', closeLinkMenu, true);

  // Shortcut app: Ctrl+1..9 tab, Ctrl+, Pengaturan, Ctrl +/-/0 zoom.
  // Hanya di webview agent utama (Rust menyuntikkan __bywanAgentWebview);
  // popup login tidak menangani sinyal shortcut, jadi di sana Ctrl+wheel
  // dan Ctrl +/- dibiarkan ke perilaku bawaan WebView2, bukan dicegat
  // lalu hilang.
  const agentWebview = window.__bywanAgentWebview === true;
  window.addEventListener('keydown', (event) => {
    if (!agentWebview) return;
    if (!event.ctrlKey || event.altKey || event.metaKey) return;
    const key = event.key;
    if (key === ',' || /^[1-9]$/.test(key) || key === '=' || key === '+'
        || key === '-' || key === '0') {
      event.preventDefault();
      event.stopPropagation();
      signal(SHORTCUT, { key });
    }
  }, true);

  // --- Zoom Ctrl+scroll / pinch + pill persen + toolbar PDF ------------
  // Langkah zoom dikirim sebagai float ke Rust (zoom_active, clamp
  // 0.25-5, persisten per agent); Rust membalas lewat eval
  // window.__bywanZoomSet(next) sesudah set_zoom, itu yang mengupdate
  // persen (angka otoritatif, bukan tebakan halaman) dan memunculkan
  // pill persen: di halaman web biasa pill muncul tiap zoom berubah
  // (Ctrl +/-/0, Ctrl+wheel, pinch) lalu fade sesudah ~2,5 detik; di
  // PDF toolbar lengkapnya tetap kelihatan. Klik persen = reset 100%.
  //
  // BATAS PDF VIEWER INTERNAL WebView2: PDF dibuka viewer bawaan
  // WebView2 (halaman internal, bukan dokumen halaman biasa). Script
  // suntikan (AddScriptToExecuteOnDocumentCreated) umumnya TIDAK jalan
  // di viewer itu, jadi toolbar DOM/pan/Ctrl+wheel di bawah hanya
  // bekerja di dokumen yang benar-benar menjalankan init.js (mis. PDF
  // yang dirender sebagai dokumen HTML/embed oleh situs, atau halaman
  // biasa untuk Ctrl+wheel). Di viewer internal, zoom/pan adalah milik
  // viewer-nya sendiri dan tidak bisa dijangkau DOM dari sini; yang
  // tetap berlaku dari app adalah set_zoom per webview (Ctrl +/-/0
  // bila sinyalnya sampai, dan zoom persisten yang diterapkan Rust
  // saat webview dibuat). Ini harus dibuktikan di laptop Windows,
  // render lokal tidak membuktikannya.
  if (agentWebview) {
    const ZOOM_MIN = 0.25;
    const ZOOM_MAX = 5;
    let knownZoom = 1;
    let toolbar = null;
    let percentBtn = null;
    let zoomButtons = []; // minus/plus/fit, hanya tampil di PDF
    let pendingStep = 0;
    let flushTimer = null;
    let pillTimer = null;
    let pillHideTimer = null;
    let suppressPillOnce = false; // balasan zoom-sync awal, bukan perubahan
    let pdfMode = null;

    const clampZoom = (z) => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, z));
    const renderPercent = () => {
      if (percentBtn) percentBtn.textContent = Math.round(knownZoom * 100) + '%';
      // Kursor grab hanya saat PDF ter-zoom (pan drag aktif).
      try {
        document.documentElement.style.cursor =
          (pdfMode && knownZoom > 1.01) ? 'grab' : '';
      } catch (e) { /* diam */ }
    };
    // Pill persen: PDF = toolbar tetap; web = muncul, fade 2,5 dtk.
    const showZoomPill = () => {
      if (!toolbar) return;
      if (pillTimer) { clearTimeout(pillTimer); pillTimer = null; }
      if (pillHideTimer) { clearTimeout(pillHideTimer); pillHideTimer = null; }
      toolbar.style.display = 'flex';
      // Paksa reflow supaya transisi opacity jalan dari keadaan fade.
      void toolbar.offsetWidth;
      toolbar.style.opacity = '1';
      toolbar.style.pointerEvents = 'auto';
      if (!pdfMode) {
        pillTimer = setTimeout(() => {
          pillTimer = null;
          toolbar.style.opacity = '0';
          toolbar.style.pointerEvents = 'none';
          pillHideTimer = setTimeout(() => {
            pillHideTimer = null;
            if (!pdfMode) toolbar.style.display = 'none';
          }, 320);
        }, 2500);
      }
    };
    // Dipanggil Rust via eval sesudah SETIAP zoom_active (keyboard,
    // wheel, pinch, toolbar, reset): persen otoritatif + pill muncul.
    window.__bywanZoomSet = (z) => {
      const value = Number(z);
      if (Number.isFinite(value) && value > 0) {
        knownZoom = clampZoom(value);
        renderPercent();
        if (suppressPillOnce) suppressPillOnce = false;
        else showZoomPill();
      }
    };

    // Sinyal judul diantrikan 40ms/sinyal: wheel/pinch menghasilkan
    // puluhan event, jadi langkah diakumulasi dan dikirim satu sinyal
    // per ~60ms, bukan satu sinyal per event (antrean banjir/dibuang).
    const flushZoom = () => {
      flushTimer = null;
      if (!pendingStep) return;
      const step = Math.max(-0.6, Math.min(0.6, pendingStep));
      pendingStep = 0;
      signal(SHORTCUT, { key: 'zoom', step: Math.round(step * 1000) / 1000 });
    };
    const queueZoomStep = (step) => {
      if (!Number.isFinite(step) || step === 0) return;
      pendingStep += step;
      // Optimistis: persen langsung bergerak, Rust mengoreksi via eval.
      knownZoom = clampZoom(knownZoom + step);
      renderPercent();
      showZoomPill();
      if (!flushTimer) flushTimer = setTimeout(flushZoom, 60);
    };
    const resetZoom = () => {
      pendingStep = 0;
      if (flushTimer) { clearTimeout(flushTimer); flushTimer = null; }
      knownZoom = 1;
      renderPercent();
      showZoomPill();
      signal(SHORTCUT, { key: 'zoom-reset' });
    };

    // Ctrl+wheel: satu notch mouse (deltaY ~100-120px) = langkah
    // ~0.10-0.12, setara Ctrl+. Pinch trackpad di Windows/Chromium
    // datang sebagai wheel ctrlKey ber-delta kecil, jadi tercakup di
    // sini dan terakumulasi halus oleh queueZoomStep.
    window.addEventListener('wheel', (event) => {
      if (!event.ctrlKey) return;
      event.preventDefault();
      event.stopPropagation();
      let px = event.deltaY;
      if (event.deltaMode === 1) px *= 40; // baris -> px
      else if (event.deltaMode === 2) px *= window.innerHeight || 800; // halaman
      queueZoomStep(-px * 0.001);
    }, { capture: true, passive: false });

    // Gesture pinch (Safari/WebKit; Chromium Windows memakai jalur
    // ctrl+wheel di atas, handler ini diam kalau event-nya tidak ada).
    let gestureScale = 0;
    window.addEventListener('gesturestart', (event) => {
      event.preventDefault();
      gestureScale = event.scale || 1;
    }, { passive: false });
    window.addEventListener('gesturechange', (event) => {
      event.preventDefault();
      const scale = event.scale || 1;
      if (gestureScale > 0) queueZoomStep(knownZoom * (scale / gestureScale - 1));
      gestureScale = scale;
    }, { passive: false });
    window.addEventListener('gestureend', (event) => {
      event.preventDefault();
      gestureScale = 0;
      if (flushTimer) { clearTimeout(flushTimer); flushZoom(); }
    }, { passive: false });

    // Toolbar melayang bawah-tengah, hanya dokumen PDF: URL .pdf
    // (pathname, query/hash tidak mengganggu) atau contentType PDF
    // (PDF tanpa ekstensi). Ikon universal minus/plus/fit tanpa label
    // terlihat; title + aria-label yang menjelaskan. Fit = reset 100%
    // (Ctrl+0): lebar halaman PDF tidak diketahui dari sini, jadi
    // fit-width sejati tidak diklaim.
    const isPdfDocument = () => {
      try {
        return /\.pdf$/i.test(location.pathname || '')
          || document.contentType === 'application/pdf';
      } catch (e) { return false; }
    };
    const ICONS = {
      minus: '<path d="M5 12h14"/>',
      plus: '<path d="M12 5v14M5 12h14"/>',
      fit: '<path d="M8 3H5a2 2 0 0 0-2 2v3"/><path d="M21 8V5a2 2 0 0 0-2-2h-3"/>'
        + '<path d="M3 16v3a2 2 0 0 0 2 2h3"/><path d="M16 21h3a2 2 0 0 0 2-2v-3"/>',
    };
    const buildToolbar = () => {
      const style = document.createElement('style');
      style.textContent = [
        '.bywan-pdf-zoom{position:fixed;left:50%;bottom:18px;'
          + 'transform:translateX(-50%);z-index:2147483647;display:flex;'
          + 'align-items:center;gap:2px;padding:6px;border-radius:14px;'
          + 'opacity:0;transition:opacity .3s ease;'
          + 'font:14px system-ui,sans-serif;user-select:none;'
          + 'background:rgba(255,255,255,.94);color:#111;'
          + 'border:1px solid #d8d8d8;box-shadow:0 10px 28px rgba(0,0,0,.28)}',
        '.bywan-pdf-zoom button{appearance:none;border:0;background:none;'
          + 'color:inherit;width:36px;height:36px;border-radius:8px;'
          + 'display:flex;align-items:center;justify-content:center;'
          + 'cursor:pointer;font:inherit;padding:0}',
        '.bywan-pdf-zoom button:hover{background:#e10600;color:#fff}',
        '.bywan-pdf-zoom button:focus-visible{outline:2px solid #e10600;'
          + 'outline-offset:1px}',
        '.bywan-pdf-zoom svg{width:18px;height:18px;fill:none;'
          + 'stroke:currentColor;stroke-width:2;stroke-linecap:round;'
          + 'stroke-linejoin:round}',
        '.bywan-pdf-zoom .bywan-pdf-pct{width:auto;min-width:56px;'
          + 'font-variant-numeric:tabular-nums}',
        '@media (prefers-color-scheme:dark){'
          + '.bywan-pdf-zoom{background:rgba(17,17,17,.92);color:#f5f5f5;'
          + 'border-color:#333}}',
      ].join('');
      const bar = document.createElement('div');
      bar.className = 'bywan-pdf-zoom';
      bar.setAttribute('role', 'toolbar');
      bar.setAttribute('aria-label', 'Zoom PDF');
      const makeBtn = (icon, label, action) => {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.title = label;
        btn.setAttribute('aria-label', label);
        btn.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true" '
          + 'focusable="false">' + ICONS[icon] + '</svg>';
        btn.addEventListener('click', action);
        return btn;
      };
      percentBtn = document.createElement('button');
      percentBtn.type = 'button';
      percentBtn.className = 'bywan-pdf-pct';
      percentBtn.title = 'Klik: reset 100% (Ctrl+0)';
      percentBtn.setAttribute('aria-label', 'Zoom, klik untuk reset 100% (Ctrl+0)');
      percentBtn.addEventListener('click', resetZoom);
      zoomButtons = [
        makeBtn('minus', 'Perkecil (Ctrl+-)', () => queueZoomStep(-0.1)),
        makeBtn('plus', 'Perbesar (Ctrl++)', () => queueZoomStep(0.1)),
        makeBtn('fit', 'Pas / reset 100% (Ctrl+0)', resetZoom),
      ];
      bar.append(zoomButtons[0], percentBtn, zoomButtons[1], zoomButtons[2]);
      document.documentElement.append(style, bar);
      toolbar = bar;
      renderPercent();
      // Minta zoom persisten saat ini ke Rust; balasannya eval
      // __bywanZoomSet, persen awal tidak menebak 100%. Balasan sync
      // ini tidak memunculkan pill (bukan perubahan zoom).
      suppressPillOnce = true;
      signal(SHORTCUT, { key: 'zoom-sync' });
    };
    const syncToolbar = () => {
      try {
        if (!toolbar) buildToolbar();
        const pdf = isPdfDocument();
        if (pdf !== pdfMode) {
          pdfMode = pdf;
          zoomButtons.forEach((btn) => { btn.style.display = pdf ? 'flex' : 'none'; });
          if (pdf) {
            showZoomPill(); // toolbar PDF tetap, tanpa fade
          } else if (!pillTimer) {
            toolbar.style.display = 'none';
            toolbar.style.opacity = '0';
            toolbar.style.pointerEvents = 'none';
          }
        }
        renderPercent();
      } catch (e) { /* diam */ }
    };
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', syncToolbar);
    } else {
      syncToolbar();
    }
    // Navigasi SPA mengganti URL tanpa muat ulang dokumen.
    window.addEventListener('popstate', syncToolbar);
    window.addEventListener('hashchange', syncToolbar);
    setInterval(syncToolbar, 1000);

    // Pan drag saat ter-zoom: seret dokumen, scroll mengikuti.
    // Kontainer scroll dicari dari target (ancestor yang bisa scroll),
    // jatuh ke scrollingElement dokumen. Viewer PDF internal WebView2
    // tidak punya kontainer di DOM halaman ini (dan script ini umumnya
    // tidak jalan di sana), jadi pan ini hanya untuk dokumen PDF yang
    // dirender sebagai HTML/embed; di viewer internal pan milik viewer.
    let pan = null;
    const scrollContainerOf = (node) => {
      let el = node && node.nodeType === 1 ? node : null;
      while (el && el !== document.body) {
        try {
          const cs = getComputedStyle(el);
          if (/(auto|scroll)/.test(cs.overflowX + cs.overflowY)
              && (el.scrollWidth > el.clientWidth
                || el.scrollHeight > el.clientHeight)) return el;
        } catch (e) { /* diam */ }
        el = el.parentElement;
      }
      return document.scrollingElement || document.documentElement;
    };
    document.addEventListener('pointerdown', (event) => {
      if (!pdfMode || !toolbar) return;
      if (toolbar.contains(event.target)) return;
      const middle = event.button === 1;
      if (!middle && (event.button !== 0 || knownZoom <= 1.01)) return;
      if (event.target.closest
          && event.target.closest('a,button,input,textarea,select,[contenteditable]')) return;
      pan = {
        id: event.pointerId, x: event.clientX, y: event.clientY,
        active: middle, scroller: scrollContainerOf(event.target),
      };
      if (middle) event.preventDefault();
    }, true);
    document.addEventListener('pointermove', (event) => {
      if (!pan || event.pointerId !== pan.id) return;
      const dx = event.clientX - pan.x;
      const dy = event.clientY - pan.y;
      if (!pan.active && Math.hypot(dx, dy) < 4) return; // klik biasa tetap klik
      if (!pan.active) {
        pan.active = true;
        try { document.documentElement.style.cursor = 'grabbing'; } catch (e) { /* diam */ }
      }
      event.preventDefault();
      if (pan.scroller) {
        pan.scroller.scrollLeft -= dx;
        pan.scroller.scrollTop -= dy;
      } else {
        window.scrollBy(-dx, -dy);
      }
      pan.x = event.clientX;
      pan.y = event.clientY;
    }, true);
    const endPan = (event) => {
      if (pan && event.pointerId === pan.id) {
        pan = null;
        renderPercent(); // kursor kembali grab/kosong
      }
    };
    document.addEventListener('pointerup', endPan, true);
    document.addEventListener('pointercancel', endPan, true);
  }
})();
