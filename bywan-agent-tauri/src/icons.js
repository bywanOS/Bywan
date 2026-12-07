'use strict';

// Sistem ikon shell: satu set 24px. Ikon UI garis mengikuti ketebalan
// per gaya tema (--icon-stroke/--icon-cap/--icon-join) dan warna tema.
// Ikon merek agent adalah aset RESMI layanannya, disalin apa adanya
// (byte-per-byte, hash sama dengan index.json pustaka ikon) ke
// src/assets/brand/ dan ditampilkan sebagai <img> tanpa gambar
// ulang, tanpa tint, tanpa filter: Claude, ChatGPT, Gemini,
// WhatsApp, Crosswalk, Perplexity, Grok. Pengecualian jujur: Muse
// BELUM resmi -- fetch muse.ai terblokir dari VM (status "blocked"
// di index.json, tidak ada aset), jadi tanda Muse di bawah masih
// gambar ulang lama untuk sementara sampai aset resminya berhasil
// diambil. Avatar agent (manual menimpa otomatis) tetap menimpa
// ikon merek di daftar, preview form, pop-out, dan tombol melayang;
// ikon merek hanya tampil kalau tidak ada avatar. Tanpa hotlink,
// tanpa emoji/font ikon. Tombol melayang tetap memakai
// button-icon.png pilihan Mr Wan (atau avatar agent aktif).
(function () {
  const PATHS = {
    // Talk: gelembung chat grup (bukan merek layanan luar).
    talk: '<path d="M4 5h16v11H9l-5 4z"/><path d="M8 10.5h.01M12 10.5h.01M16 10.5h.01"/>',
    users: '<circle cx="9" cy="8" r="3.2"/><path d="M3.5 19c.6-3 2.8-4.5 5.5-4.5s4.9 1.5 5.5 4.5"/><circle cx="17" cy="9" r="2.6"/><path d="M15.6 14.6c2.4.1 4.2 1.6 4.9 4.4"/>',
    // Muse (SEMENTARA, belum aset resmi -- lihat kepala file):
    // M cair biru gradasi gambar ulang lama, warna merek.
    // __GRAD__ diganti id unik per ikon di icon(): referensi gradasi
    // ke defs di subtree tersembunyi (dialog lain) tidak terlukis.
    muse: '<defs><linearGradient id="__GRAD__" x1="0" y1="0" x2="1" y2="1">'
      + '<stop offset="0" stop-color="#38bdf8"/><stop offset=".55" stop-color="#2f7bff"/>'
      + '<stop offset="1" stop-color="#1d4ed8"/></linearGradient></defs>'
      + '<path class="brand-muse" fill="url(#__GRAD__)" d="M2.8 20.2V8.2c0-3.3 2.8-4.8 5.3-2.6L12 9.1l3.9-3.5'
      + 'c2.5-2.2 5.3-.7 5.3 2.6v12h-4v-9.6L12 15.2 6.8 10.6v9.6z"/>',
    // Claude/ChatGPT/Gemini/WhatsApp/Crosswalk/Perplexity/Grok
    // tidak digambar di sini lagi: aset resminya di BRAND_ASSETS.
    userPlus: '<circle cx="10" cy="8" r="3.5"/><path d="M4 20c.7-3.4 3-5 6-5 1.5 0 2.8.5 3.8 1.4"/><path d="M18 14v6M15 17h6"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    pencil: '<path d="M4 20l1-4L16.5 4.5a2.1 2.1 0 0 1 3 3L8 19z"/><path d="M14.5 6.5l3 3"/>',
    back: '<path d="M14.5 5L8 12l6.5 7"/>',
    forward: '<path d="M9.5 5L16 12l-6.5 7"/>',
    reload: '<path d="M20 12a8 8 0 1 1-2.3-5.6"/><path d="M20 3v5h-5"/>',
    update: '<path d="M21 12a9 9 0 1 1-2.6-6.4"/><path d="M21 3v6h-6"/>',
    gear: '<circle cx="12" cy="12" r="6.8"/><circle cx="12" cy="12" r="2.8"/><path d="M12 2.5V5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3l1.8 1.8M16.9 16.9l1.8 1.8M18.7 5.3l-1.8 1.8M7.1 16.9l-1.8 1.8"/>',
    bell: '<path d="M6 16v-5a6 6 0 1 1 12 0v5l1.5 3h-15z"/><path d="M10 21a2.2 2.2 0 0 0 4 0"/>',
    download: '<path d="M12 4v11M6.5 10.5L12 16l5.5-5.5M4 20h16"/>',
    check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    close: '<path d="M6 6l12 12M18 6L6 18"/>',
    lock: '<rect x="5" y="11" width="14" height="9"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/><path d="M12 15.5h.01"/>',
    palette: '<path d="M12 3a9 9 0 1 0 0 18c1.4 0 2-1 1.6-2.2-.3-1 .5-1.8 1.6-1.8H17a4.5 4.5 0 0 0 4.5-4.5C21.5 7.6 17.2 3 12 3z"/><circle cx="7.5" cy="10.5" r="1"/><circle cx="12" cy="7.5" r="1"/><circle cx="16.5" cy="10.5" r="1"/>',
    gauge: '<path d="M4 14a8 8 0 1 1 16 0"/><path d="M12 14l4-4"/><path d="M2 18h20"/>',
    power: '<path d="M12 3v8"/><path d="M6.3 6.5a8 8 0 1 0 11.4 0"/>',
    layers: '<path d="M12 3l9 5-9 5-9-5z"/><path d="M3 13l9 5 9-5"/>',
    trash: '<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6"/>',
    compass: '<circle cx="12" cy="12" r="9"/><path d="M15.5 8.5l-2 5-5 2 2-5z"/>',
    bolt: '<path d="M13 2L4.5 13.5H11L9.5 22 19 10h-6.5z"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
    folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    tag: '<path d="M3 3h8l10 10-8 8L3 11z"/><path d="M7.5 7.5h.01"/>',
    server: '<rect x="3" y="4" width="18" height="7"/><rect x="3" y="13" width="18" height="7"/><path d="M7 7.5h.01M7 16.5h.01"/>',
  };

  // Ikon per layanan (field service dari proses utama, bebas dari
  // nama tampil jadi rename tidak mengganti ikon). Grup = panel semua
  // agent; custom tanpa layanan dikenal = user-plus.
  const SERVICE_ICONS = {
    muse: 'muse',
    claude: 'claude',
    chatgpt: 'chatgpt',
    gemini: 'gemini',
    whatsapp: 'whatsapp',
    crosswalk: 'crosswalk',
    perplexity: 'perplexity',
    grok: 'grok',
    grup: 'users',
    talk: 'talk',
  };

  // Ikon chip preset form tambah agent: merek layanannya.
  const PRESET_ICONS = Object.assign({}, SERVICE_ICONS, { custom: 'plus' });

  const BRAND_ICONS = ['muse', 'claude', 'chatgpt', 'gemini', 'whatsapp',
    'crosswalk', 'perplexity', 'grok'];

  // Aset merek resmi, disalin verbatim dari pustaka ikon
  // (icon-library/index.json) ke src/assets/brand/. Sumber resmi:
  // Claude claude.ai/favicon.svg; ChatGPT
  // chatgpt.com/unauth-mweb/images/favicon.svg (menyesuaikan
  // prefers-color-scheme sendiri; color-scheme shell disetel
  // theme-apply.js mengikuti terang/gelap tema); Gemini ikon
  // manifest 512 dari gstatic; WhatsApp maskable 512 dari
  // static.whatsapp.net; Crosswalk crosswalk.to/logo.svg;
  // Perplexity perplexity.ai/favicon.svg; Grok
  // grok.com/icon-512x512.png. Path relatif ke dokumen shell --
  // semua halaman shell (overlay/popout/button/index) ada di
  // src/, jadi assets/brand/... selalu ketemu, termasuk di
  // frontendDist Tauri. Muse tidak ada di sini: aset resminya
  // belum berhasil diambil (blocked), masih PATHS.muse di atas.
  const BRAND_ASSETS = {
    claude: 'assets/brand/claude-favicon.svg',
    chatgpt: 'assets/brand/chatgpt-favicon.svg',
    gemini: 'assets/brand/gemini-icon-512x512.png',
    whatsapp: 'assets/brand/whatsapp-maskable-512x512.svg',
    crosswalk: 'assets/brand/crosswalk-logo.svg',
    perplexity: 'assets/brand/perplexity-favicon.svg',
    grok: 'assets/brand/grok-icon-512x512.png',
  };

  let gradSeq = 0;
  function icon(name, className) {
    const asset = BRAND_ASSETS[name];
    if (asset) {
      return '<img class="icon brand-icon brand-img'
        + (className ? ' ' + className : '') + '" src="' + asset
        + '" alt="" aria-hidden="true" draggable="false">';
    }
    // Id gradasi unik per salinan ikon: defs selalu di svg yang sama
    // dengan pemakainya, jadi tidak pernah menunjuk subtree hidden.
    const body = (PATHS[name] || PATHS.plus)
      .split('__GRAD__').join('bywan-grad-' + (++gradSeq));
    const brand = BRAND_ICONS.includes(name) ? ' brand-icon' : '';
    return '<svg class="icon' + brand + (className ? ' ' + className : '')
      + '" viewBox="0 0 24 24" aria-hidden="true" focusable="false">'
      + body + '</svg>';
  }

  window.bywanIcon = icon;
  window.bywanAgentIcon = function (account) {
    if (!account) return 'userPlus';
    return SERVICE_ICONS[account.service] || 'userPlus';
  };
  window.bywanPresetIcon = function (presetId) {
    return PRESET_ICONS[presetId] || 'plus';
  };

  // Ikon statis di HTML: <span data-icon="gear"></span> diisi di sini,
  // script dimuat di akhir body jadi elemennya sudah ada.
  document.querySelectorAll('[data-icon]').forEach((el) => {
    el.innerHTML = icon(el.getAttribute('data-icon'));
  });
})();
