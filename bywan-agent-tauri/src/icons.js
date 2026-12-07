'use strict';

// Sistem ikon shell: satu set 24px. Ikon UI garis mengikuti ketebalan
// per gaya tema (--icon-stroke/--icon-cap/--icon-join) dan warna tema.
// Ikon merek agent adalah tanda mereknya sendiri dengan WARNA MEREK
// ASLI (kelas brand-* di styles.css), tidak pernah ditint aksen tema:
// Muse biru, Claude terracotta, ChatGPT hitam/putih netral, Gemini
// gradasi, WhatsApp hijau, Crosswalk zebra biru. Vektor lokal, tanpa
// hotlink, tanpa ikon generik, tanpa emoji/font ikon. Tombol melayang
// tetap memakai button-icon.png pilihan Mr Wan (atau avatar agent
// aktif kalau dipasang).
(function () {
  const PATHS = {
    users: '<circle cx="9" cy="8" r="3.2"/><path d="M3.5 19c.6-3 2.8-4.5 5.5-4.5s4.9 1.5 5.5 4.5"/><circle cx="17" cy="9" r="2.6"/><path d="M15.6 14.6c2.4.1 4.2 1.6 4.9 4.4"/>',
    // Muse: M cair biru gradasi (warna merek, bukan aksen tema).
    // __GRAD__ diganti id unik per ikon di icon(): referensi gradasi
    // ke defs di subtree tersembunyi (dialog lain) tidak terlukis.
    muse: '<defs><linearGradient id="__GRAD__" x1="0" y1="0" x2="1" y2="1">'
      + '<stop offset="0" stop-color="#38bdf8"/><stop offset=".55" stop-color="#2f7bff"/>'
      + '<stop offset="1" stop-color="#1d4ed8"/></linearGradient></defs>'
      + '<path class="brand-muse" fill="url(#__GRAD__)" d="M2.8 20.2V8.2c0-3.3 2.8-4.8 5.3-2.6L12 9.1l3.9-3.5'
      + 'c2.5-2.2 5.3-.7 5.3 2.6v12h-4v-9.6L12 15.2 6.8 10.6v9.6z"/>',
    // Claude: ledakan asterisk sinar meruncing tebal terracotta,
    // memenuhi tile (bukan asterisk kecil tipis).
    claude: '<path class="brand-claude" d="M11.07 9.36L12.00 1.20L12.93 9.36ZM12.51 9.25L16.70 3.86L14.13 10.18ZM13.82 9.87L21.01 6.80L14.75 11.49ZM14.64 11.07L21.00 12.00L14.64 12.93ZM14.75 12.51L21.35 17.40L13.82 14.13ZM14.13 13.82L16.80 20.31L12.51 14.75ZM12.93 14.64L12.00 23.00L11.07 14.64ZM11.49 14.75L7.40 19.97L9.87 13.82ZM10.18 14.13L2.82 17.30L9.25 12.51ZM9.36 12.93L3.00 12.00L9.36 11.07ZM9.25 11.49L2.99 6.80L10.18 9.87ZM9.87 10.18L7.20 3.69L11.49 9.25Z"/>',
    // ChatGPT: simpul heksagonal — tiga gelung membulat bersilangan,
    // hitam/putih mengikuti terang-gelap tema (netral, bukan aksen).
    chatgpt: '<g class="brand-chatgpt"><rect x="8.6" y="3.2" width="6.8" height="17.6" rx="3.4"/>'
      + '<rect x="8.6" y="3.2" width="6.8" height="17.6" rx="3.4" transform="rotate(60 12 12)"/>'
      + '<rect x="8.6" y="3.2" width="6.8" height="17.6" rx="3.4" transform="rotate(120 12 12)"/></g>',
    // Gemini: kilau empat ujung cekung gradasi biru-ungu-pink.
    gemini: '<defs><linearGradient id="__GRAD__" x1="0" y1="1" x2="1" y2="0">'
      + '<stop offset="0" stop-color="#4285f4"/><stop offset=".52" stop-color="#9b72cb"/>'
      + '<stop offset="1" stop-color="#d96570"/></linearGradient></defs>'
      + '<path class="brand-gemini" fill="url(#__GRAD__)" d="M12 1.6c.7 5.9 4.5 9.7 10.4 10.4-5.9.7-9.7 4.5-10.4 10.4'
      + '-.7-5.9-4.5-9.7-10.4-10.4C7.5 11.3 11.3 7.5 12 1.6z"/>',
    // WhatsApp: gelembung hijau #25D366 berekor + telepon putih.
    whatsapp: '<path class="brand-whatsapp" d="M20.9 11.6a8.4 8.4 0 0 1-12.35 7.45L3.1 20.7'
      + 'l1.75-5.3A8.4 8.4 0 1 1 20.9 11.6z"/>'
      + '<path class="brand-whatsapp-phone" d="M9.05 7.55c.18-.42.4-.45.62-.45h.5c.17 0 .4-.06.55.42'
      + 'l.72 1.85c.07.18.03.42-.1.58l-.52.66c-.13.16-.12.36.02.55a7.6 7.6 0 0 0 2.6 2.3c.2.1.4.08.56-.08'
      + 'l.62-.68c.15-.16.36-.2.57-.12l1.9.92c.4.2.42.36.36.62-.12.55-.72 1.18-1.35 1.32-.45.1-1.05.18-2.6-.42'
      + 'a10.9 10.9 0 0 1-4.35-3.7c-.85-1.18-1.15-2.05-1.02-2.78.07-.42.55-1.32.92-1.99z"/>',
    // Crosswalk: zebra cross biru perspektif (garis melebar ke bawah).
    crosswalk: '<g class="brand-crosswalk"><path d="M7.6 2.8h8.8l.8 3.2H6.8z"/>'
      + '<path d="M6 7.9h12l1 3.4H5z"/><path d="M4.2 13.2h15.6l1.1 3.6H3.1z"/>'
      + '<path d="M2.2 18.7h19.6l1.2 3.8H1z"/></g>',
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
    perplexity: '<g class="brand-perplexity"><circle cx="12" cy="12" r="9"/><path d="M15.5 8.5l-2 5-5 2 2-5z"/></g>',
    grok: '<path class="brand-grok" d="M13 2L4.5 13.5H11L9.5 22 19 10h-6.5z"/>',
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
  };

  // Ikon chip preset form tambah agent: merek layanannya.
  const PRESET_ICONS = Object.assign({}, SERVICE_ICONS, { custom: 'plus' });

  const BRAND_ICONS = ['muse', 'claude', 'chatgpt', 'gemini', 'whatsapp',
    'crosswalk', 'perplexity', 'grok'];

  let gradSeq = 0;
  function icon(name, className) {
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
