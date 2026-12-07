'use strict';

// Terapkan tema shell dua lapis dari state proses utama:
// gaya (data-style: bentuk/radius/blur/huruf) + warna (CSS variable).
// Keduanya independen; ganti gaya tidak mereset warna, sebaliknya juga.
// Dipakai semua jendela shell: overlay, tombol melayang, pop-out.
window.applyBywanTheme = function applyBywanTheme(state) {
  const styles = ['bywan', 'rounded', 'glass', 'android'];
  const index = state && Number.isInteger(state.themeStyle)
    ? state.themeStyle : 0;
  document.documentElement.dataset.style = styles[index] || 'bywan';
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
