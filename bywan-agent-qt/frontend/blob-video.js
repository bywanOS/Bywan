// Tangkap video di halaman agent, level 2 (Mr Wan 2026-12-11).
// Level 1 (1.0.31) cuma bereaksi ke klik unduh/anchor blob dan
// cuma di frame atas: galeri + chat tetap blank, temp kosong.
// Bukti log jaringan: tidak ada request media/mp4 yang kena
// interceptor. Jadi sekarang semua jalur di dalam halaman
// di-hook sejak DocumentCreation, termasuk subframe:
//   1. fetch + XMLHttpRequest: response video di-clone, blob-nya
//      disimpan, dikirim ke pemutar native pas ada niat pengguna
//      (klik video/kartu/play/unduh) atau fetch-nya sendiri
//      datang sesudah klik itu.
//   2. MediaSource/SourceBuffer.appendBuffer: segmen ditampung,
//      dirakit jadi fMP4 pas endOfStream / aliran berhenti.
//   3. MutationObserver elemen <video>: src blob/https dicatat.
//   4. Diagnostik: tiap kejadian -> console BYWAN_DIAG -> C++
//      menulis %TEMP%\bywan-video-diag.log. Query string URL
//      TIDAK pernah dicatat (bisa berisi token).
// Isi file dialirkan chunk base64 96 KB lewat console
// BYWAN_BLOB_* yang sudah ada; C++ merakit + membuka pemutar
// native. Tidak ada autoplay tanpa klik: galeri bisa preload
// banyak video, pemutar tidak boleh meledak sendiri.
(function () {
  if (window.__bywanBlobCapture) return;
  window.__bywanBlobCapture = true;

  var blobMap = new Map(); // url -> {type, size, mediaSource, ms}
  var inFlight = new Set();
  var sentAt = new Map(); // kunci -> waktu terakhir dikirim (dedupe)
  var pendingDownloadUntil = 0;
  var pendingIntentUntil = 0; // klik play/video/kartu/unduh
  var counter = 0;
  var CHUNK = 98304; // 96 KB biner -> 128 KB base64 per pesan console
  var lastCapture = null; // {blob, name, at, source}
  var lastVideoUrl = ''; // src https elemen video terakhir
  var mediaSources = []; // MediaSource yang pernah dibuat halaman

  // --- diagnostik + feedback pill ---
  function safeUrl(u) {
    try {
      var x = new URL(u, location.href);
      if (x.protocol === 'blob:' || x.protocol === 'data:')
        return x.protocol;
      return x.origin + x.pathname; // query dibuang: token
    } catch (e) { return '(url tidak terbaca)'; }
  }
  function diag(ev, detail) {
    try {
      var line = ev + (detail ? ' ' + detail : '');
      console.log('BYWAN_DIAG:' +
        encodeURIComponent(line.slice(0, 500)));
    } catch (e) { /* diagnostik tidak boleh menjatuhkan halaman */ }
  }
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
    } catch (e) { /* feedback bukan hal kritis */ }
  }

  function isVideoName(name) {
    return /\.(mp4|mov|m4v|webm|mkv)(\?|#|$)/i.test(name || '');
  }
  function isVideoMime(mime) { return /^video\//i.test(mime || ''); }
  function classify(name, mime) {
    if (isVideoName(name) || isVideoMime(mime)) return 'video';
    if (/\.[a-z0-9]{2,5}$/i.test(name || '')) return 'file';
    if (mime && !/octet-stream/i.test(mime)) return 'file';
    return 'unknown';
  }
  function nameFromUrl(u) {
    try {
      var p = new URL(u, location.href).pathname;
      var n = decodeURIComponent(p.split('/').pop() || '');
      return isVideoName(n) ? n : 'video.mp4';
    } catch (e) { return 'video.mp4'; }
  }

  function b64(bytes) {
    var bin = '';
    for (var j = 0; j < bytes.length; j += 8192)
      bin += String.fromCharCode.apply(null, bytes.subarray(j, j + 8192));
    return btoa(bin);
  }

  // Kirim Blob yang sudah di tangan ke C++ per chunk.
  async function sendBlob(blob, name, forceKind, source) {
    var key = source + ':' + (name || '') + ':' + blob.size;
    if (inFlight.has(key)) return false;
    if (Date.now() - (sentAt.get(key) || 0) < 15000) return false;
    inFlight.add(key);
    sentAt.set(key, Date.now());
    var id = 'bv' + Date.now() + (++counter);
    try {
      var mime = (blob.type || '').split(';')[0];
      var kind = forceKind || classify(name, mime);
      if (kind === 'unknown') kind = 'file';
      if (!blob.size) throw new Error('blob kosong');
      diag('kirim-mulai', 'sumber=' + source + ' kind=' + kind +
        ' mime=' + (mime || '-') + ' ukuran=' + blob.size);
      status('Mengambil video…', true);
      console.log('BYWAN_BLOB_START:' + id + ':' + kind + ':' +
        blob.size + ':' + mime + ':' +
        encodeURIComponent(name || (kind === 'video' ? 'video.mp4' : 'unduhan')));
      var seq = 0, lastShown = -1;
      for (var i = 0; i < blob.size; i += CHUNK) {
        var part = new Uint8Array(
          await blob.slice(i, i + CHUNK).arrayBuffer());
        console.log('BYWAN_BLOB_CHUNK:' + id + ':' + (seq++) + ':' + b64(part));
        var pct = Math.floor((i + part.length) * 100 / blob.size);
        if (pct !== lastShown) {
          lastShown = pct;
          status((kind === 'video' ? 'Mengambil video ' : 'Mengunduh ') +
            pct + '%', true);
        }
        await new Promise(function (res) { setTimeout(res, 0); });
      }
      console.log('BYWAN_BLOB_DONE:' + id);
      diag('kirim-selesai', 'sumber=' + source + ' ukuran=' + blob.size);
      status(kind === 'video' ? 'Video siap diputar' : 'Unduhan selesai');
      return true;
    } catch (e) {
      try { console.log('BYWAN_BLOB_ERROR:' + id + ':' +
        encodeURIComponent(String(e && e.message || e))); } catch (_) {}
      diag('kirim-gagal', 'sumber=' + source + ' ' +
        String(e && e.message || e));
      status('Video gagal diambil: ' + String(e && e.message || e));
      sentAt.delete(key);
      return false;
    } finally {
      inFlight.delete(key);
    }
  }

  async function send(url, name, forceKind) {
    if (!url) return false;
    try {
      var info = blobMap.get(url) || {};
      if (info.mediaSource) return sendMediaSource(info.ms, 'blob-ms');
      var resp = await fetch(url);
      var blob = await resp.blob();
      return sendBlob(blob, name, forceKind, 'url');
    } catch (e) {
      diag('ambil-url-gagal', safeUrl(url) + ' ' +
        String(e && e.message || e));
      status('Video gagal diambil: ' + String(e && e.message || e));
      return false;
    }
  }

  // Simpan tangkapan; kirim langsung kalau pengguna baru saja
  // klik (niat masih segar), kalau tidak tunggu klik berikutnya.
  function capture(blob, name, source) {
    if (!blob || !blob.size) return;
    lastCapture = { blob: blob, name: name || 'video.mp4',
                    at: Date.now(), source: source };
    diag('tertangkap', 'sumber=' + source + ' mime=' +
      (blob.type || '-') + ' ukuran=' + blob.size);
    if (Date.now() < pendingIntentUntil ||
        Date.now() < pendingDownloadUntil) {
      sendBlob(blob, lastCapture.name, 'video', source);
    } else {
      status('Video tertangkap, klik videonya buat memutar');
    }
  }

  // --- MediaSource: tampung segmen appendBuffer ---
  function msTotal(ms) {
    var total = 0;
    (ms.__bywanBuffers || []).forEach(function (b) { total += b.bytes; });
    return total;
  }
  function sendMediaSource(ms, source) {
    if (!ms || !ms.__bywanBuffers || !ms.__bywanBuffers.length) {
      diag('mediasource-kosong', 'sumber=' + source);
      status('Video streaming, segmennya belum tertangkap');
      return false;
    }
    // Satu SourceBuffer = fMP4 utuh. Lebih dari satu (audio dan
    // video terpisah) tidak bisa digabung tanpa muxer: ambil
    // yang terbesar (video) dan jujur di log, suara bisa hilang.
    var bufs = ms.__bywanBuffers.slice()
      .sort(function (a, b) { return b.bytes - a.bytes; });
    var main = bufs[0];
    diag('mediasource-rakit', 'buffer=' + bufs.length +
      ' mime=' + (main.mime || '-') + ' ukuran=' + main.bytes +
      (bufs.length > 1 ? ' PERINGATAN audio/video terpisah' : ''));
    var blob = new Blob(main.chunks,
      { type: (main.mime || 'video/mp4').split(';')[0] });
    return sendBlob(blob, 'video.mp4', 'video', source);
  }
  function maybeFlushMediaSource(ms) {
    // Aliran berhenti tumbuh sesudah klik: rakit apa yang ada.
    clearTimeout(ms.__bywanFlushTimer);
    ms.__bywanFlushTimer = setTimeout(function () {
      if (Date.now() < pendingIntentUntil && msTotal(ms) > 200000)
        sendMediaSource(ms, 'mediasource-berhenti');
    }, 2500);
  }
  try {
    if (typeof MediaSource !== 'undefined') {
      var origAdd = MediaSource.prototype.addSourceBuffer;
      MediaSource.prototype.addSourceBuffer = function (mime) {
        var sb = origAdd.call(this, mime);
        try {
          var rec = { mime: mime || '', chunks: [], bytes: 0 };
          sb.__bywanRec = rec;
          if (!this.__bywanBuffers) this.__bywanBuffers = [];
          this.__bywanBuffers.push(rec);
          if (mediaSources.indexOf(this) < 0) mediaSources.push(this);
          diag('mediasource-buffer', 'mime=' + (mime || '-'));
          var origAppend = sb.appendBuffer.bind(sb);
          var ms = this;
          sb.appendBuffer = function (data) {
            var copy = null;
            try {
              var view = ArrayBuffer.isView(data)
                ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength)
                : new Uint8Array(data);
              copy = view.slice(); // salin: buffer halaman bisa dipakai ulang
            } catch (e) { /* salin gagal, append asli tetap jalan */ }
            var out = origAppend(data);
            if (copy) {
              var first = rec.bytes === 0;
              rec.chunks.push(copy);
              rec.bytes += copy.length;
              if (first || rec.bytes % (1024 * 1024) < copy.length)
                diag('mediasource-segmen', 'mime=' + (rec.mime || '-') +
                  ' total=' + rec.bytes);
              if (Date.now() < pendingIntentUntil)
                maybeFlushMediaSource(ms);
            }
            return out;
          };
        } catch (e) { diag('mediasource-hook-gagal', String(e)); }
        return sb;
      };
      var origEnd = MediaSource.prototype.endOfStream;
      MediaSource.prototype.endOfStream = function () {
        diag('mediasource-selesai', 'total=' + msTotal(this));
        var out = origEnd.apply(this, arguments);
        if (Date.now() < pendingIntentUntil ||
            Date.now() < pendingDownloadUntil)
          sendMediaSource(this, 'mediasource-end');
        else if (msTotal(this) > 200000)
          status('Video streaming tertangkap, klik videonya buat memutar');
        return out;
      };
    }
  } catch (e) { diag('mediasource-hook-gagal', String(e)); }

  // --- hook createObjectURL ---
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
          mediaSource: !!isMs,
          ms: isMs ? obj : null
        });
        diag('blob-dibuat', isMs ? 'mediasource'
          : 'mime=' + ((obj && obj.type) || '-') +
            ' ukuran=' + ((obj && obj.size) || 0));
        if (!isMs && obj && obj.size &&
            (isVideoMime(obj.type) ||
             (obj.size > 100000 &&
              (!obj.type || /octet-stream/i.test(obj.type))))) {
          // Blob video lahir di halaman: simpan sebagai tangkapan
          // (kirim hanya kalau ada niat klik, lihat capture()).
          capture(obj, 'video.mp4', 'createObjectURL');
        }
      } catch (e) { /* pemetaan gagal, URL tetap dikembalikan */ }
      return url;
    };
    URL.revokeObjectURL = function (url) {
      setTimeout(function () { blobMap.delete(url); }, 30000);
      return origRevoke(url);
    };
  } catch (e) { diag('createObjectURL-hook-gagal', String(e)); }

  // --- hook fetch ---
  function looksLikeVideo(url, mime, length) {
    var path = '';
    try { path = new URL(url, location.href).pathname.toLowerCase(); }
    catch (e) { path = String(url || '').toLowerCase(); }
    if (/\.(js|css|png|jpe?g|svg|gif|webp|woff2?|json|html?)$/.test(path))
      return false;
    if (isVideoMime(mime)) return true;
    if (/\.(mp4|mov|m4v|webm|mkv)$/.test(path)) return true;
    if (length > 100000 &&
        (!mime || /octet-stream/i.test(mime)) &&
        /(video|media|stream)/.test(path))
      return true;
    return false;
  }
  try {
    var origFetch = window.fetch.bind(window);
    window.fetch = function (input, init) {
      var url = '';
      try {
        url = typeof input === 'string' ? input
          : (input && input.url) || String(input || '');
      } catch (e) { url = ''; }
      var promise = origFetch(input, init);
      // Blob/data kita sendiri jangan ditangkap ulang.
      if (/^(blob:|data:)/.test(url)) return promise;
      promise.then(function (resp) {
        try {
          var mime = (resp.headers.get('content-type') || '')
            .split(';')[0].toLowerCase();
          var length = parseInt(
            resp.headers.get('content-length') || '0', 10) || 0;
          if (!looksLikeVideo(resp.url || url, mime, length)) return;
          diag('fetch-video', 'status=' + resp.status + ' mime=' +
            (mime || '-') + ' panjang=' + length + ' ' +
            safeUrl(resp.url || url));
          if (resp.status === 206) {
            // Potongan range: bukan file utuh, jangan dirakit
            // jadi player rusak. Streaming range biasanya
            // berujung MediaSource, jalur itu yang menangkap.
            diag('fetch-video-range', 'dilewati, bukan file utuh');
            return;
          }
          resp.clone().blob().then(function (blob) {
            capture(blob, nameFromUrl(resp.url || url), 'fetch');
          }).catch(function (e) {
            diag('fetch-video-clone-gagal', String(e));
          });
        } catch (e) { diag('fetch-hook-gagal', String(e)); }
      }).catch(function () { /* fetch halaman gagal, bukan urusan kita */ });
      return promise;
    };
  } catch (e) { diag('fetch-hook-gagal', String(e)); }

  // --- hook XMLHttpRequest ---
  try {
    var origOpen = XMLHttpRequest.prototype.open;
    var origSend = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.open = function (method, url) {
      this.__bywanUrl = url;
      return origOpen.apply(this, arguments);
    };
    XMLHttpRequest.prototype.send = function () {
      var xhr = this;
      xhr.addEventListener('load', function () {
        try {
          var mime = (xhr.getResponseHeader('content-type') || '')
            .split(';')[0].toLowerCase();
          var length = parseInt(
            xhr.getResponseHeader('content-length') || '0', 10) || 0;
          if (!looksLikeVideo(xhr.responseURL || xhr.__bywanUrl,
                              mime, length))
            return;
          diag('xhr-video', 'status=' + xhr.status + ' mime=' +
            (mime || '-') + ' panjang=' + length + ' tipe-respons=' +
            (xhr.responseType || 'text') + ' ' +
            safeUrl(xhr.responseURL || xhr.__bywanUrl));
          if (xhr.status === 206) return;
          if (xhr.responseType === 'blob' && xhr.response) {
            capture(xhr.response,
              nameFromUrl(xhr.responseURL || xhr.__bywanUrl), 'xhr');
          } else if (xhr.responseType === 'arraybuffer' &&
                     xhr.response) {
            capture(new Blob([xhr.response],
                      { type: mime || 'video/mp4' }),
              nameFromUrl(xhr.responseURL || xhr.__bywanUrl), 'xhr');
          } else {
            diag('xhr-video-tidak-terbaca',
              'responseType=' + (xhr.responseType || 'text'));
          }
        } catch (e) { diag('xhr-hook-gagal', String(e)); }
      });
      return origSend.apply(this, arguments);
    };
  } catch (e) { diag('xhr-hook-gagal', String(e)); }

  // --- pantau elemen <video> ---
  var seenVideos = new WeakSet();
  function inspectVideo(v) {
    try {
      var src = v.currentSrc || v.src ||
        (v.querySelector('source') || {}).src || '';
      if (!src || v.__bywanSrc === src) return;
      v.__bywanSrc = src;
      var kind = /^blob:/.test(src) ? 'blob'
        : /^https?:/.test(src) ? 'https' : 'lain';
      diag('elemen-video', 'src=' + kind + ' ' + safeUrl(src));
      if (kind === 'https') lastVideoUrl = src;
      if (kind === 'blob') {
        var info = blobMap.get(src);
        if (info && !info.mediaSource && info.size > 100000)
          send(src, 'video.mp4', 'video'); // file blob utuh, langsung
      }
    } catch (e) { /* elemen aneh, lewati */ }
  }
  function scanVideos(root) {
    try {
      var vids = (root.querySelectorAll
        ? root.querySelectorAll('video') : []);
      for (var i = 0; i < vids.length; i++) {
        if (!seenVideos.has(vids[i])) {
          seenVideos.add(vids[i]);
          vids[i].addEventListener('loadedmetadata', function () {
            inspectVideo(this);
          });
        }
        inspectVideo(vids[i]);
      }
      if (root.tagName === 'VIDEO') inspectVideo(root);
    } catch (e) { /* scan gagal, observer tetap jalan */ }
  }
  try {
    var observer = new MutationObserver(function (muts) {
      for (var i = 0; i < muts.length; i++) {
        var m = muts[i];
        if (m.type === 'attributes' && m.target.tagName === 'VIDEO')
          inspectVideo(m.target);
        for (var j = 0; j < m.addedNodes.length; j++) {
          var n = m.addedNodes[j];
          if (n.nodeType === 1) scanVideos(n);
        }
      }
    });
    var startObserve = function () {
      if (!document.documentElement) return;
      observer.observe(document.documentElement, {
        childList: true, subtree: true,
        attributes: true, attributeFilter: ['src']
      });
      scanVideos(document);
    };
    if (document.documentElement) startObserve();
    else document.addEventListener('DOMContentLoaded', startObserve);
  } catch (e) { diag('observer-gagal', String(e)); }

  // Dipakai tombol "Putar video" suntikan di main.cpp.
  window.__bywanSendBlobVideo = function (url, name) {
    diag('tombol-putar', safeUrl(url));
    pendingIntentUntil = Date.now() + 20000;
    var info = blobMap.get(url);
    if (info && info.mediaSource)
      return sendMediaSource(info.ms, 'tombol-mediasource');
    if (lastCapture && Date.now() - lastCapture.at < 120000) {
      sendBlob(lastCapture.blob, lastCapture.name, 'video',
        lastCapture.source);
      return true;
    }
    send(url, name || 'video.mp4', 'video');
    return true;
  };
  window.__bywanBlobInfo = function (url) {
    return blobMap.get(url) || null;
  };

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
  // Niat pengguna: kirim tangkapan segar / segmen MediaSource /
  // URL https yang diketahui. Kalau belum ada apa-apa, jendela
  // niat dibiarkan terbuka, fetch sesudah klik yang mengirim.
  function actOnIntent(reason) {
    pendingIntentUntil = Date.now() + 20000;
    diag('niat', reason);
    if (lastCapture && Date.now() - lastCapture.at < 120000) {
      sendBlob(lastCapture.blob, lastCapture.name, 'video',
        lastCapture.source);
      return true;
    }
    for (var i = mediaSources.length - 1; i >= 0; i--) {
      if (msTotal(mediaSources[i]) > 200000) {
        sendMediaSource(mediaSources[i], 'niat-mediasource');
        return true;
      }
    }
    if (lastVideoUrl) {
      diag('niat-url-https', safeUrl(lastVideoUrl));
      console.log('BYWAN_PLAY_VIDEO:' + lastVideoUrl);
      return true;
    }
    status('Menunggu file video dari halaman…', true);
    setTimeout(function () {
      if (pill && pill.textContent.indexOf('Menunggu') === 0) {
        diag('niat-tidak-ketemu', reason);
        status('File video tidak ketemu dari halaman');
      }
    }, 8000);
    return false;
  }

  document.addEventListener('click', function (e) {
    var t = e.target;
    if (!t || !t.closest) return;

    var a = t.closest('a[download], a[href^="blob:"], a[href^="data:"]');
    if (a && /^(blob:|data:)/.test(a.href || '')) {
      var name = a.getAttribute('download') || '';
      var info = blobMap.get(a.href) || {};
      var kind = classify(name, info.type);
      if (Date.now() < pendingDownloadUntil && kind === 'unknown')
        kind = 'video';
      diag('klik-anchor-blob', 'nama=' + (name || '-') +
        ' mime=' + (info.type || '-') + ' kind=' + kind);
      e.preventDefault();
      e.stopPropagation();
      send(a.href, name || (kind === 'video' ? 'video.mp4' : 'unduhan'),
        kind === 'unknown' ? null : kind);
      return;
    }

    var b = t.closest('button, [role="button"]');
    var label = b ? ((b.getAttribute('aria-label') || '') + ' ' +
      (b.textContent || '')).toLowerCase() : '';
    var isDownload = label.indexOf('download') >= 0 ||
      label.indexOf('unduh') >= 0;
    var isPlay = /\b(play|putar|tonton|watch)\b/.test(label);
    var vidEl = t.closest('video');
    var cardVid = !vidEl && t.closest
      ? (t.closest('div, section, article, li, a') || document)
          .querySelector('video')
      : null;

    if (isDownload && b.id !== 'bywan-video-fallback') {
      pendingDownloadUntil = Date.now() + 20000;
      diag('klik-unduh', 'label=' + label.trim().slice(0, 60));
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
          actOnIntent('unduh-mediasource');
          return; // klik dibiarkan: halaman mungkin buat blob file
        }
        e.preventDefault();
        e.stopPropagation();
        send(vsrc, 'video.mp4', 'video');
        return;
      }
      actOnIntent('unduh-tanpa-blob');
      return;
    }

    if (vidEl || isPlay || cardVid) {
      // Klik play/galeri/chat: jangan cegat kliknya, halaman
      // perlu jalan supaya fetch/MediaSource-nya terjadi dan
      // tertangkap hook. Kita kirim dari tangkapan yang ada,
      // atau fetch sesudah klik ini yang mengirim sendiri.
      actOnIntent(vidEl ? 'klik-video' : isPlay ? 'klik-play'
        : 'klik-kartu-video');
    }
  }, true);

  diag('hook-terpasang', 'frame=' +
    (window.top === window ? 'atas' : 'sub') + ' ' +
    safeUrl(location.href));
})();
