// Tema Talk sebelum render pertama (termasuk layar setup sebelum
// config Supabase tersimpan): fragment dari Bywan Agent
// (#themeStyle=&theme= atau #bywan-talk-config=<base64url JSON>)
// menang atas simpanan lokal; tanpa fragment pakai simpanan lokal.
// app.js mengulang + mempersist tema yang sama dan mendengar
// hashchange, jadi ganti tema di app langsung kesync tanpa reload.
(function () {
  var STYLES = ["bywan", "rounded", "glass", "android", "nebula"];
  var COLORS = [
    ["#000000", "#e61b1b", "#ffffff", "#a8a8a8", "#141414", "#ffffff"],
    ["#ffffff", "#e61b1b", "#111111", "#666666", "#f0f0f0", "#ffffff"],
    ["#f5efe0", "#c0392b", "#2b2118", "#7a6a58", "#ede3d0", "#ffffff"],
    ["#06283d", "#29b6f6", "#ffffff", "#9cc4d8", "#0b3a56", "#06283d"],
    ["#0e2417", "#43a047", "#ffffff", "#a5c4ae", "#173a26", "#ffffff"],
    ["#1e1033", "#9c4dff", "#ffffff", "#c3aee0", "#2c1a4a", "#ffffff"],
    ["#2b0f1e", "#ff5c9e", "#ffffff", "#e0aec4", "#3d1830", "#2b0f1e"],
    ["#fff8e1", "#f9a825", "#2b2118", "#8a7a5a", "#fff0c2", "#2b2118"],
    ["#1c1c1e", "#9e9e9e", "#ffffff", "#b0b0b0", "#2c2c2e", "#111111"],
    ["#000000", "#e61b1b", "#ffffff", "#a8a8a8", "#141414", "#ffffff"],
  ];
  var theme = { style: 4, color: 0 };
  try {
    var saved = JSON.parse(localStorage.getItem("bywan-talk-theme"));
    if (saved) theme = { style: saved.style, color: saved.color };
  } catch (e) {}
  function idx(v, max) {
    var n = Number(v);
    return Number.isInteger(n) && n >= 0 && n < max ? n : null;
  }
  try {
    var f = new URLSearchParams(location.hash.slice(1));
    var q = new URLSearchParams(location.search);
    var style = idx(q.get("style") ?? f.get("style") ?? f.get("themeStyle"), 5);
    var color = idx(q.get("color") ?? f.get("color") ?? f.get("theme"), 10);
    var m = location.hash.match(/#bywan-talk-config=([A-Za-z0-9_-]+)/);
    if (m) {
      var j = JSON.parse(atob(m[1].replace(/-/g, "+").replace(/_/g, "/")));
      if (style == null) style = idx(j.themeStyle ?? j.style, 5);
      if (color == null) color = idx(j.theme ?? j.color, 10);
    }
    if (style != null) theme.style = style;
    if (color != null) theme.color = color;
    if (style != null || color != null) {
      localStorage.setItem("bywan-talk-theme", JSON.stringify(theme));
    }
  } catch (e) {}
  if (idx(theme.style, 5) == null) theme.style = 4;
  if (idx(theme.color, 10) == null) theme.color = 0;
  document.documentElement.dataset.style = STYLES[theme.style];
  var c = COLORS[theme.color];
  if (theme.color === 9
      && matchMedia("(prefers-color-scheme: light)").matches) c = COLORS[1];
  var root = document.documentElement.style;
  root.setProperty("--bg", c[0]); root.setProperty("--accent", c[1]);
  root.setProperty("--text", c[2]); root.setProperty("--muted", c[3]);
  root.setProperty("--surface", c[4]); root.setProperty("--on-accent", c[5]);
})();
