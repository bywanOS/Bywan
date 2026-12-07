'use strict';

// Terapkan warna tema shell dari state proses utama sebagai CSS variable.
// Dipakai semua jendela shell: overlay, tombol melayang, pop-out, utama.
window.applyBywanTheme = function applyBywanTheme(state) {
  const c = state && state.themeColors;
  if (!c) return;
  const root = document.documentElement.style;
  root.setProperty('--bg', c.bg);
  root.setProperty('--accent', c.accent);
  root.setProperty('--text', c.text);
  root.setProperty('--muted', c.muted);
  root.setProperty('--surface', c.surface);
  root.setProperty('--on-accent', c.onAccent);
};
