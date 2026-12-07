'use strict';

// Tombol melayang ikon Bywan: klik membuka daftar agent, seret memindah
// posisinya (diingat app). Tanpa header, halaman memenuhi jendela.

const btn = document.getElementById('btn-float');
let drag = null;

btn.addEventListener('pointerdown', (event) => {
  drag = { x: event.screenX, y: event.screenY, moved: false };
  btn.setPointerCapture(event.pointerId);
});

btn.addEventListener('pointermove', (event) => {
  if (!drag) return;
  const dx = event.screenX - drag.x;
  const dy = event.screenY - drag.y;
  if (Math.abs(dx) + Math.abs(dy) < 4 && !drag.moved) return;
  drag.moved = true;
  drag.x = event.screenX;
  drag.y = event.screenY;
  window.bywanAgent.moveButton(dx, dy);
});

btn.addEventListener('pointerup', () => {
  const wasDrag = drag && drag.moved;
  drag = null;
  if (!wasDrag) window.bywanAgent.toggleOverlay('agents');
});

// Avatar agent aktif (manual, atau otomatis dari halamannya)
// menggantikan ikon bawaan tombol; tanpa avatar kembali ke
// button-icon.png pilihan Mr Wan.
const floatImg = document.getElementById('btn-float-img');
function renderAvatar(state) {
  const active = state && Array.isArray(state.accounts)
    ? state.accounts.find((a) => a.id === state.activeId) : null;
  const src = (active && active.avatar) || 'button-icon.png';
  if (floatImg.dataset.src !== src) {
    floatImg.dataset.src = src;
    floatImg.src = src;
  }
  floatImg.classList.toggle('has-avatar', !!(active && active.avatar));
}

// Titik merah selama ada agent yang belum dikunjungi.
const dot = document.getElementById('unread-dot');
function renderDot(state) {
  window.applyBywanTheme(state);
  renderAvatar(state);
  const hasUnread = !!(state && state.hasUnread);
  dot.hidden = !hasUnread;
  btn.setAttribute('aria-label', hasUnread
    ? 'Daftar agent, ada notifikasi belum dibaca' : 'Daftar agent');
  btn.title = hasUnread ? 'Daftar agent, ada notifikasi belum dibaca' : 'Daftar agent';
}
window.bywanAgent.onState(renderDot);
window.bywanAgent.getState().then(renderDot);

btn.addEventListener('keydown', (event) => {
  if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault();
    window.bywanAgent.toggleOverlay('agents');
  }
});
