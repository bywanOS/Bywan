// Tangkap video blob di halaman agent (Mr Wan 2026-12-11).
// Bukti log jaringan: tidak ada request media/mp4 sama sekali dan
// folder temp kosong, jadi file video Muse lahir sebagai blob di
// halaman (anchor download blob:/MediaSource), bukan URL jaringan
// yang bisa ditangkap interceptor. Script ini dipasang C++ sejak
// DocumentCreation (QWebEngineScript MainWorld) supaya hook
// URL.createObjectURL keburu sebelum halaman membuat blob-nya,
// lalu isi blob dialirkan per chunk base64 lewat console
// BYWAN_BLOB_* ke C++ yang merakit file dan membuka pemutar
// native. Pola sama DOWNLOAD_CLICK_JS APK yang sudah terbukti.
(function () {
  if (window.__bywanBlobCapture) return;
  window.__bywanBlobCapture = true;

  var blobMap = new Map(); // url -> {type, size, mediaSource}
  var inFlight = new Set();
  var sentAt = new Map(); // url -> waktu terakhir dikirim (dedupe)
  var pendingDownloadUntil = 0;
  var counter = 0;
  var CHUNK = 98304; // 96 KB biner -> 128 KB base64 per pesan console

  // --- feedback kecil di halaman, tidak menghalangi konten ---
  var pill = null, pillTimer = 0;
  function status(text, sticky) {
    try {
      if (!pill) {
        pill = document.createElement('div');
        pill.id = 'bywan-blob-status';
        pill.style.cssText = 'position:fixed;right:14px;bottom:58px;' +
          'z-index:2147483647;background:#111;color:#fff;' +
          'border:1px solid #444;border-radius:999px;padding:8px 14px;' +
          'font:600 13px system-ui;opacity:.94;pointer-events:none;' +
          'max-width:80vw;white-space:nowrap;overflow:hidden;' +
          'text-overflow:ellipsis';
        (document.body || document.documentElement).appendChild(pill);
      }
      pill.textContent = text;
      pill.style.display = '';
      clearTimeout(pillTimer);
      if (!sticky)
        pillTimer = setTimeout(function () {
          if (pill) pill.style.display = 'none';
        }, 4000);
    } catch (e) { /* halaman aneh, feedback bukan hal kritis */ }
  }

  function isVideoName(name) {
    return /\.(mp4|mov|m4v|webm|mkv)(\?|#|$)/i.test(name || '');
  }
  function isVideoMime(mime) {
    return /^video\//i.test(mime || '');
  }
  // 'video' | 'file' | 'unknown' dari nama + mime yang diketahui
  // sebelum fetch. Unknown diputuskan sesudah blob terbaca.
  function classify(name, mime) {
    if (isVideoName(name) || isVideoMime(mime)) return 'video';
    if (/\.[a-z0-9]{2,5}$/i.test(name || '')) return 'file';
    if (mime && !/octet-stream/i.test(mime)) return 'file';
    return 'unknown';
  }

  function b64(bytes) {
    var bin = '';
    for (var j = 0; j < bytes.length; j += 8192)
      bin += String.fromCharCode.apply(null, bytes.subarray(j, j + 8192));
    return btoa(bin);
  }

  async function send(url, name, forceKind) {
    if (!url || inFlight.has(url)) return false;
    var last = sentAt.get(url) || 0;
    if (Date.now() - last < 15000) return false; // anchor + timer dobel
    inFlight.add(url);
    sentAt.set(url, Date.now());
    var id = 'bv' + Date.now() + (++counter);
    try {
      status('Mengambil video…', true);
      var resp = await fetch(url);
      var blob = await resp.blob();
      var info = blobMap.get(url) || {};
      if (info.mediaSource)
        throw new Error('streaming MediaSource, bukan file blob');
      var mime = (blob.type || info.type || '').split(';')[0];
      var kind = forceKind || classify(name, mime);
      if (kind === 'unknown') kind = 'file'; // aman: simpan, jangan putar
      if (!blob.size) throw new Error('blob kosong');
      console.log('BYWAN_BLOB_START:' + id + ':' + kind + ':' +
        blob.size + ':' + mime + ':' +
        encodeURIComponent(name || (kind === 'video' ? 'video.mp4' : 'unduhan')));
      var seq = 0, lastShown = 0;
      for (var i = 0; i < blob.size; i += CHUNK) {
        var part = new Uint8Array(
          await blob.slice(i, i + CHUNK).arrayBuffer());
        console.log('BYWAN_BLOB_CHUNK:' + id + ':' + (seq++) + ':' + b64(part));
        var pct = Math.floor((i + part.length) * 100 / blob.size);
        if (pct !== lastShown && Date.now() - lastShown > 0) {
          lastShown = pct;
          status((kind === 'video' ? 'Mengambil video ' : 'Mengunduh ') +
            pct + '%', true);
        }
        // Serahkan giliran ke halaman tiap chunk: UI tidak beku
        // walau file besar.
        await new Promise(function (res) { setTimeout(res, 0); });
      }
      console.log('BYWAN_BLOB_DONE:' + id);
      status(kind === 'video' ? 'Video siap diputar' : 'Unduhan selesai');
      return true;
    } catch (e) {
      try { console.log('BYWAN_BLOB_ERROR:' + id + ':' +
        encodeURIComponent(String(e && e.message || e))); } catch (_) {}
      status('Video gagal diambil: ' + String(e && e.message || e));
      sentAt.delete(url); // boleh coba lagi manual
      return false;
    } finally {
      inFlight.delete(url);
    }
  }

  // Dipakai tombol "Putar video" suntikan di main.cpp.
  window.__bywanSendBlobVideo = function (url, name) {
    var info = blobMap.get(url);
    if (info && info.mediaSource) {
      status('Video streaming, belum bisa diambil sebagai file');
      return false;
    }
    sentAt.delete(url); // klik manual selalu boleh
    send(url, name || 'video.mp4', 'video');
    return true;
  };
  window.__bywanBlobInfo = function (url) {
    return blobMap.get(url) || null;
  };

  // --- hook createObjectURL: petakan blob yang dibuat halaman ---
  try {
    var origCreate = URL.createObjectURL.bind(URL);
    var origRevoke = URL.revokeObjectURL.bind(URL);
    URL.createObjectURL = function (obj) {
      var url = origCreate(obj);
      try {
        var isMs = typeof MediaSource !== 'undefined' &&
          obj instanceof MediaSource;
        blobMap.set(url, {
          type: isMs ? '' : (obj && obj.type) || '',
          size: isMs ? 0 : (obj && obj.size) || 0,
          mediaSource: !!isMs
        });
        // Halaman baru saja membuat blob sesudah pengguna klik
        // tombol unduh: kemungkinan besar ini file videonya,
        // walau anchor download-nya tidak pernah diklik beneran.
        // Tunggu sebentar, anchor yang diklik programatik akan
        // tertangkap handler klik dan dedupe mencegah dobel.
        if (!isMs && Date.now() < pendingDownloadUntil &&
            (isVideoMime(obj && obj.type) ||
             (((obj && obj.size) || 0) > 100000 &&
              (!obj.type || /octet-stream/i.test(obj.type))))) {
          var captured = url;
          setTimeout(function () {
            if (Date.now() < pendingDownloadUntil)
              send(captured, 'video.mp4', 'video');
          }, 700);
        }
      } catch (e) { /* pemetaan gagal, URL tetap dikembalikan */ }
      return url;
    };
    URL.revokeObjectURL = function (url) {
      // Jangan hapus peta seketika: anchor download sering
      // di-revoke tepat sesudah klik, fetch kita bisa balapan.
      setTimeout(function () { blobMap.delete(url); }, 30000);
      return origRevoke(url);
    };
  } catch (e) { /* hook gagal, handler klik tetap jalan */ }

  function blobAnchorIn(scope) {
    return scope.querySelector(
      'a[download][href^="blob:"], a[href^="blob:"], ' +
      'a[download][href^="data:video"], a[href^="data:video"]');
  }
  function blobVideoIn(scope) {
    var vids = scope.querySelectorAll('video');
    for (var i = 0; i < vids.length; i++) {
      var src = vids[i].currentSrc || vids[i].src ||
        (vids[i].querySelector('source') || {}).src || '';
      if (/^blob:/.test(src)) return src;
    }
    return '';
  }

  document.addEventListener('click', function (e) {
    var t = e.target;
    if (!t || !t.closest) return;

    // Anchor download blob/data:video. Anchor https dibiarkan,
    // jalur unduhan native C++ sudah menanganinya (mp4 -> player).
    var a = t.closest('a[download], a[href^="blob:"], a[href^="data:"]');
    if (a && /^(blob:|data:)/.test(a.href || '')) {
      var name = a.getAttribute('download') || '';
      var info = blobMap.get(a.href) || {};
      var kind = classify(name, info.type);
      if (Date.now() < pendingDownloadUntil && kind === 'unknown')
        kind = 'video';
      e.preventDefault();
      e.stopPropagation();
      send(a.href, name || (kind === 'video' ? 'video.mp4' : 'unduhan'),
        kind === 'unknown' ? null : kind);
      return;
    }

    // Tombol unduh/download (label teks atau aria-label).
    var b = t.closest('button, [role="button"]');
    if (!b || b.id === 'bywan-video-fallback') return;
    var label = ((b.getAttribute('aria-label') || '') + ' ' +
      (b.textContent || '')).toLowerCase();
    if (label.indexOf('download') < 0 && label.indexOf('unduh') < 0)
      return;
    pendingDownloadUntil = Date.now() + 15000;
    var scope = b.closest('div, section, article, li, main') || document;
    var link = blobAnchorIn(scope) || blobAnchorIn(document);
    if (link) {
      e.preventDefault();
      e.stopPropagation();
      send(link.href,
        link.getAttribute('download') || 'video.mp4', 'video');
      return;
    }
    var vsrc = blobVideoIn(scope) || blobVideoIn(document);
    if (vsrc) {
      var vinfo = blobMap.get(vsrc);
      if (vinfo && vinfo.mediaSource) {
        // Streaming: biarkan klik jalan, halaman mungkin membuat
        // blob file sesudahnya dan hook di atas yang menangkap.
        status('Menunggu file video dari halaman…', true);
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      send(vsrc, 'video.mp4', 'video');
      return;
    }
    // Belum ada blob: biarkan klik jalan. Halaman yang membuat
    // blob/anchor sesudah ini tertangkap hook + handler anchor.
    status('Menunggu file video dari halaman…', true);
    setTimeout(function () {
      if (Date.now() >= pendingDownloadUntil) return;
      // Tidak ada blob datang dalam 6 detik: jujur ke pengguna,
      // jangan pill menggantung selamanya.
      if (pill && pill.textContent.indexOf('Menunggu') === 0)
        status('File video tidak ketemu dari halaman');
    }, 6000);
  }, true);
})();
