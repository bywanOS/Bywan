'use strict';

// Sistem ikon shell: satu set garis 24px, satu ketebalan garis per gaya
// tema (diatur CSS variable --icon-stroke/--icon-cap/--icon-join).
// Tanpa emoji, tanpa font ikon. Dipakai overlay + pop-out; tombol
// melayang tetap memakai button-icon.png pilihan Mr Wan.
(function () {
  const PATHS = {
    users: '<circle cx="9" cy="8" r="3.2"/><path d="M3.5 19c.6-3 2.8-4.5 5.5-4.5s4.9 1.5 5.5 4.5"/><circle cx="17" cy="9" r="2.6"/><path d="M15.6 14.6c2.4.1 4.2 1.6 4.9 4.4"/>',
    cat: '<path d="M5 4l3.2 2.4h7.6L19 4v7c0 5-3.1 8-7 8s-7-3-7-8V4z"/><path d="M9 12h.01M15 12h.01"/><path d="M10.6 15.4h2.8l-1.4 1.4z"/>',
    nib: '<path d="M12 3l5 8-5 10L7 11z"/><circle cx="12" cy="11" r="1.6"/><path d="M12 12.6V21"/>',
    book: '<path d="M12 6C10.2 4.5 7.8 4 4 4v14c3.8 0 6.2.5 8 2 1.8-1.5 4.2-2 8-2V4c-3.8 0-6.2.5-8 2z"/><path d="M12 6v14"/>',
    code: '<path d="M8 7l-5 5 5 5M16 7l5 5-5 5M13.5 4.5l-3 15"/>',
    bridge: '<rect x="3" y="7" width="7" height="7"/><rect x="14" y="10" width="7" height="7"/><path d="M10 10.5h4M6.5 14v4h11"/>',
    chat: '<path d="M21 11.5a8.5 8.5 0 0 1-12.4 7.5L3 21l2-5.4A8.5 8.5 0 1 1 21 11.5z"/><path d="M9.2 8.2c.2 3.4 2.9 6.1 6.3 6.3l1.2-2.2-2.7-1.1-1 .9a7.4 7.4 0 0 1-2-2l.9-1-1.1-2.7z"/>',
    sparkle: '<path d="M11 3l1.7 6.3L19 11l-6.3 1.7L11 19l-1.7-6.3L3 11l6.3-1.7z"/><path d="M18.5 3v4M16.5 5h4"/>',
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
    layers: '<path d="M12 3l9 5-9 5-9-5z"/><path d="M3 13l9 5 9-5"/>',
    trash: '<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6"/>',
    compass: '<circle cx="12" cy="12" r="9"/><path d="M15.5 8.5l-2 5-5 2 2-5z"/>',
    bolt: '<path d="M13 2L4.5 13.5H11L9.5 22 19 10h-6.5z"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
    folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    tag: '<path d="M3 3h8l10 10-8 8L3 11z"/><path d="M7.5 7.5h.01"/>',
    server: '<rect x="3" y="4" width="18" height="7"/><rect x="3" y="13" width="18" height="7"/><path d="M7 7.5h.01M7 16.5h.01"/>',
  };

  // Ikon per agent bawaan; agent custom selalu user-plus.
  const AGENT_ICONS = {
    grup: 'users',
    wanna: 'cat',
    allfaa: 'nib',
    claude: 'book',
    chatgpt: 'code',
    crosswalk: 'bridge',
    gemini: 'sparkle',
    whatsapp: 'chat',
  };

  // Ikon chip preset form tambah agent.
  const PRESET_ICONS = {
    muse: 'cat',
    claude: 'book',
    chatgpt: 'code',
    gemini: 'sparkle',
    whatsapp: 'chat',
    perplexity: 'compass',
    grok: 'bolt',
    custom: 'plus',
  };

  function icon(name, className) {
    const body = PATHS[name] || PATHS.sparkle;
    return '<svg class="icon' + (className ? ' ' + className : '')
      + '" viewBox="0 0 24 24" aria-hidden="true" focusable="false">'
      + body + '</svg>';
  }

  window.bywanIcon = icon;
  window.bywanAgentIcon = function (account) {
    if (!account || account.custom) return 'userPlus';
    return AGENT_ICONS[account.id] || 'userPlus';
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
