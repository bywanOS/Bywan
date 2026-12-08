'use strict';

// Jembatan shell lokal ke proses Rust. Hanya jendela shell (tombol,
// overlay, pop-out) yang memuat file ini; halaman agent remote tidak
// pernah diberi akses API Tauri.
(function () {
  const tauri = window.__TAURI__;
  const invoke = (cmd, args) => tauri.core.invoke(cmd, args || {});
  const listen = (event, callback) => {
    tauri.event.listen(event, (e) => callback(e.payload));
  };
  window.bywanAgent = {
    getState: () => invoke('get_state'),
    onState: (callback) => listen('state', callback),
    switchAccount: (id) => invoke('switch_account', { id }),
    addCustomAccount: (input) => invoke('add_custom_account', { input }),
    updateCustomAccount: (id, input) => invoke('update_custom_account', { id, input }),
    renameAccount: (id, name, note) => invoke('rename_account', { id, name, note: note || '' }),
    setAccountAvatar: (id, avatar) => invoke('set_account_avatar', { id, avatar: avatar || null }),
    deleteCustomAccount: (id, deleteSession) => invoke('delete_custom_account', { id, deleteSession: deleteSession === true }),
    nav: (action) => invoke('nav', { action }),
    openExternal: () => invoke('open_external'),
    toggleOverlay: (kind) => invoke('toggle_overlay', { kind }),
    moveButton: (dx, dy) => invoke('move_button', { dx, dy }),
    closeOverlay: () => invoke('close_overlay'),
    onOverlayKind: (callback) => listen('overlay-kind', callback),
    setNotifications: (enabled) => invoke('set_notifications', { enabled }),
    setMemorySaver: (enabled) => invoke('set_memory_saver', { enabled }),
    setOpenLinksExternal: (enabled) => invoke('set_open_links_external', { enabled }),
    closeAgent: (id) => invoke('close_agent', { id }),
    setTheme: (index) => invoke('set_theme', { index }),
    setThemeStyle: (index) => invoke('set_theme_style', { index }),
    setLanguage: (language) => invoke('set_language', { language }),
    setTalkConfig: (url, anonKey, clearAnonKey) => invoke('set_talk_config',
      { url, anonKey: anonKey || null, clearAnonKey: clearAnonKey === true }),
    onPopout: (callback) => listen('popout', callback),
    openDownload: (id, target) => invoke('open_download', { id, target }),
    dismissPopout: (downloadId) => invoke('dismiss_popout', { downloadId: downloadId || null }),
    checkUpdate: () => invoke('check_update'),
    applyUpdate: () => invoke('apply_update'),
  };
})();
