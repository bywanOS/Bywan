'use strict';

// Sistem ikon shell: satu set 24px. Ikon UI garis mengikuti ketebalan
// per gaya tema (--icon-stroke/--icon-cap/--icon-join); ikon merek
// agent adalah tanda mereknya sendiri (vektor lokal, tanpa hotlink,
// tanpa ikon generik) — bentuk merek didahulukan, yang masih berupa
// garis tetap mengikuti gaya. Tanpa emoji, tanpa font ikon. Tombol
// melayang tetap memakai button-icon.png pilihan Mr Wan.
(function () {
  const PATHS = {
    users: '<circle cx="9" cy="8" r="3.2"/><path d="M3.5 19c.6-3 2.8-4.5 5.5-4.5s4.9 1.5 5.5 4.5"/><circle cx="17" cy="9" r="2.6"/><path d="M15.6 14.6c2.4.1 4.2 1.6 4.9 4.4"/>',
    // Muse: huruf M tegas + bintang kecil di kanan atas.
    muse: '<path d="M3.8 20V5.2L10.6 12l6.8-6.8V20"/><path class="brand-fill" d="M19.9 1.6l.85 2.25 2.25.85-2.25.85-.85 2.25-.85-2.25-2.25-.85 2.25-.85z"/>',
    // Claude: ledakan asterisk sinar meruncing dari tengah.
    claude: '<path class="brand-fill" d="M11.90 10.40L12.64 2.82L12.32 10.43ZM12.53 10.49L15.45 5.23L12.91 10.68ZM13.22 10.96L20.05 6.77L13.44 11.31ZM13.60 11.90L19.78 12.54L13.57 12.32ZM13.51 12.53L20.02 16.09L13.32 12.91ZM13.04 13.22L16.03 18.21L12.69 13.44ZM12.10 13.60L11.34 21.38L11.68 13.57ZM11.47 13.51L8.50 18.86L11.09 13.32ZM10.78 13.04L4.37 16.96L10.56 12.69ZM10.40 12.10L4.52 11.48L10.43 11.68ZM10.49 11.47L3.54 7.69L10.68 11.09ZM10.96 10.78L7.70 5.37L11.31 10.56Z"/>',
    // ChatGPT: simpul heksagonal — tiga gelung membulat bersilangan.
    chatgpt: '<rect x="8.6" y="3.2" width="6.8" height="17.6" rx="3.4"/><rect x="8.6" y="3.2" width="6.8" height="17.6" rx="3.4" transform="rotate(60 12 12)"/><rect x="8.6" y="3.2" width="6.8" height="17.6" rx="3.4" transform="rotate(120 12 12)"/>',
    // Gemini: kilau empat ujung cekung.
    gemini: '<path class="brand-fill" d="M12 2.2c.65 5.55 4.25 9.15 9.8 9.8-5.55.65-9.15 4.25-9.8 9.8-.65-5.55-4.25-9.15-9.8-9.8 5.55-.65 9.15-4.25 9.8-9.8z"/>',
    // WhatsApp: gelembung chat berekor + gagang telepon di dalamnya.
    whatsapp: '<path d="M20.9 11.6a8.4 8.4 0 0 1-12.35 7.45L3.1 20.7l1.75-5.3A8.4 8.4 0 1 1 20.9 11.6z"/><path class="brand-fill" d="M9.05 7.55c.18-.42.4-.45.62-.45h.5c.17 0 .4-.06.55.42l.72 1.85c.07.18.03.42-.1.58l-.52.66c-.13.16-.12.36.02.55a7.6 7.6 0 0 0 2.6 2.3c.2.1.4.08.56-.08l.62-.68c.15-.16.36-.2.57-.12l1.9.92c.4.2.42.36.36.62-.12.55-.72 1.18-1.35 1.32-.45.1-1.05.18-2.6-.42a10.9 10.9 0 0 1-4.35-3.7c-.85-1.18-1.15-2.05-1.02-2.78.07-.42.55-1.32.92-1.99z"/>',
    // Crosswalk: simpul-simpul terhubung (jembatan antar agent).
    crosswalk: '<path d="M6.2 16.8L12 7.4l5.8 9.4M6.2 16.8h11.6"/><circle class="brand-fill" cx="12" cy="6.4" r="2.5"/><circle class="brand-fill" cx="5.4" cy="17.6" r="2.5"/><circle class="brand-fill" cx="18.6" cy="17.6" r="2.5"/>',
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
    perplexity: 'compass',
    grok: 'bolt',
    grup: 'users',
  };

  // Ikon chip preset form tambah agent: merek layanannya.
  const PRESET_ICONS = Object.assign({}, SERVICE_ICONS, { custom: 'plus' });

  function icon(name, className) {
    const body = PATHS[name] || PATHS.plus;
    return '<svg class="icon' + (className ? ' ' + className : '')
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
