'use strict';

// Jendela overlay: daftar agent dan Pengaturan melayang di atas halaman.
// Halaman agent di jendela utama tidak digeser dan tidak dipersempit.
// Tombol + di daftar membuka form tambah agent custom; agent custom
// punya tombol Edit untuk ganti nama/URL atau menghapusnya.

const els = {
  dialog: document.getElementById('agent-dialog'),
  listView: document.getElementById('agent-list-view'),
  agentList: document.getElementById('agent-list'),
  hint: document.getElementById('dialog-hint'),
  addBtn: document.getElementById('btn-add-agent'),
  formView: document.getElementById('custom-form-view'),
  form: document.getElementById('custom-form'),
  formTitle: document.getElementById('custom-form-title'),
  preset: document.getElementById('custom-preset'),
  name: document.getElementById('custom-name'),
  url: document.getElementById('custom-url'),
  error: document.getElementById('custom-error'),
  note: document.getElementById('custom-note'),
  saveBtn: document.getElementById('btn-custom-save'),
  cancelBtn: document.getElementById('btn-custom-cancel'),
  deleteZone: document.getElementById('custom-delete-zone'),
  deleteBtn: document.getElementById('btn-custom-delete'),
  deleteConfirm: document.getElementById('custom-delete-confirm'),
  deleteText: document.getElementById('custom-delete-text'),
  deleteSession: document.getElementById('custom-delete-session'),
  deleteYesBtn: document.getElementById('btn-custom-delete-yes'),
  deleteNoBtn: document.getElementById('btn-custom-delete-no'),
  settings: document.getElementById('settings'),
  settingsClose: document.getElementById('btn-settings-close'),
  backBtn: document.getElementById('btn-back'),
  forwardBtn: document.getElementById('btn-forward'),
  reloadBtn: document.getElementById('btn-reload'),
  openSettingsBtn: document.getElementById('btn-open-settings'),
  checkUpdateBtn: document.getElementById('btn-check-update'),
  applyUpdateBtn: document.getElementById('btn-apply-update'),
  notificationsToggle: document.getElementById('set-notifications'),
  themeGrid: document.getElementById('theme-grid'),
  updateStatus: document.getElementById('update-status'),
  updateNotes: document.getElementById('update-notes'),
};

let currentState = null;
let kind = new URLSearchParams(location.search).get('kind') === 'settings' ? 'settings' : 'agents';
// null = form tambah baru; id = form edit agent custom itu.
let editingId = null;
let formOpen = false;
let presetsReady = false;

function showKind(next) {
  kind = next === 'settings' ? 'settings' : 'agents';
  els.dialog.hidden = kind !== 'agents';
  els.settings.hidden = kind !== 'settings';
  if (kind === 'agents') {
    if (formOpen) {
      els.name.focus();
    } else {
      const active = els.agentList.querySelector('.agent-item.active');
      if (active) active.focus();
    }
  } else {
    els.settingsClose.focus();
  }
}

function renderAgentList(state) {
  els.agentList.innerHTML = '';
  state.accounts.forEach((account, index) => {
    const li = document.createElement('li');
    li.className = 'agent-row';
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'agent-item' + (account.id === state.activeId ? ' active' : '');
    if (account.id === state.activeId) btn.setAttribute('aria-current', 'page');
    btn.setAttribute('aria-label', 'Buka ' + account.name + ', ' + account.role
      + (account.unread ? ', ada notifikasi belum dibaca' : ''));

    const key = document.createElement('span');
    key.className = 'agent-key';
    key.textContent = String(index + 1);
    key.setAttribute('aria-hidden', 'true');

    const text = document.createElement('span');
    text.className = 'agent-text';
    const name = document.createElement('span');
    name.className = 'agent-name';
    name.textContent = account.name;
    const role = document.createElement('span');
    role.className = 'agent-role';
    role.textContent = account.role;
    text.append(name, document.createElement('br'), role);

    btn.append(key, text);
    if (account.unread) {
      const dot = document.createElement('span');
      dot.className = 'agent-dot';
      dot.setAttribute('aria-hidden', 'true');
      btn.append(dot);
    }
    btn.addEventListener('click', async () => {
      await window.bywanAgent.switchAccount(account.id);
    });
    li.append(btn);

    // Hanya agent custom yang bisa diedit/dihapus.
    if (account.custom) {
      const edit = document.createElement('button');
      edit.type = 'button';
      edit.className = 'agent-edit' + (account.id === state.activeId ? ' active' : '');
      edit.textContent = 'Edit';
      edit.setAttribute('aria-label', 'Edit agent ' + account.name);
      edit.addEventListener('click', () => openForm(account));
      li.append(edit);
    }
    els.agentList.append(li);
  });
  if (state.shortcutHint) els.hint.textContent = state.shortcutHint;
}

function renderThemes(state) {
  els.themeGrid.innerHTML = '';
  (state.themes || []).forEach((theme, index) => {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'theme-btn' + (index === state.theme ? ' active' : '');
    btn.setAttribute('role', 'radio');
    btn.setAttribute('aria-checked', index === state.theme ? 'true' : 'false');
    btn.setAttribute('aria-label', 'Tema ' + theme.name);
    const swatch = document.createElement('span');
    swatch.className = 'theme-swatch';
    swatch.setAttribute('aria-hidden', 'true');
    swatch.style.background = 'linear-gradient(135deg, '
      + theme.swatch.bg + ' 55%, ' + theme.swatch.accent + ' 55%)';
    const label = document.createElement('span');
    label.textContent = theme.name;
    btn.append(swatch, label);
    if (index === state.theme) {
      const check = document.createElement('span');
      check.className = 'theme-check';
      check.textContent = '\u2713';
      check.setAttribute('aria-hidden', 'true');
      btn.append(check);
    }
    btn.addEventListener('click', () => window.bywanAgent.setTheme(index));
    els.themeGrid.append(btn);
  });
}

function render(state) {
  currentState = state;
  window.applyBywanTheme(state);
  renderThemes(state);
  document.getElementById('set-version').textContent = 'v' + state.version;
  document.getElementById('set-profiles').textContent = state.sessionsDir;
  document.getElementById('set-manifest').textContent = state.manifestUrl;
  if (els.notificationsToggle.checked !== state.notificationsEnabled) {
    els.notificationsToggle.checked = state.notificationsEnabled;
  }
  els.backBtn.disabled = !state.canGoBack;
  els.forwardBtn.disabled = !state.canGoForward;
  if (!presetsReady && Array.isArray(state.presets)) {
    els.preset.innerHTML = '';
    for (const preset of state.presets) {
      const option = document.createElement('option');
      option.value = preset.id;
      option.textContent = preset.label;
      option.dataset.url = preset.url;
      option.dataset.label = preset.label;
      els.preset.append(option);
    }
    presetsReady = true;
  }
  renderAgentList(state);
}

// --- Form tambah/edit agent custom -------------------------------------

function setFormError(message) {
  els.error.textContent = message || '';
  els.error.hidden = !message;
}

function selectedPreset() {
  const option = els.preset.selectedOptions[0];
  return option
    ? { id: option.value, label: option.dataset.label, url: option.dataset.url }
    : { id: 'custom', label: 'Custom URL', url: '' };
}

function presetForUrl(url) {
  if (!currentState || !Array.isArray(currentState.presets)) return 'custom';
  const hit = currentState.presets.find((p) => p.url && p.url === url);
  return hit ? hit.id : 'custom';
}

function openForm(account) {
  editingId = account ? account.id : null;
  formOpen = true;
  els.listView.hidden = true;
  els.formView.hidden = false;
  els.formTitle.textContent = account ? 'Edit agent' : 'Tambah agent';
  els.saveBtn.textContent = account ? 'Simpan' : 'Tambah agent';
  els.note.textContent = account
    ? 'Ganti nama atau URL tidak mengganti sesi login agent ini. '
      + 'URL baru langsung dimuat di tabnya.'
    : 'Agent ini dapat tab dan sesi loginnya sendiri, terpisah dari '
      + 'agent lain. Login email/kode sekali di tabnya.';
  els.preset.value = account ? presetForUrl(account.url) : 'muse';
  const preset = selectedPreset();
  els.name.value = account ? account.name : preset.label;
  els.url.value = account ? account.url : preset.url;
  els.deleteZone.hidden = !account;
  els.deleteConfirm.hidden = true;
  els.deleteSession.checked = false;
  if (account) {
    els.deleteText.textContent = 'Hapus ' + account.name + ' dari daftar?';
  }
  setFormError('');
  els.name.focus();
  els.name.select();
}

function closeForm() {
  formOpen = false;
  editingId = null;
  els.formView.hidden = true;
  els.listView.hidden = false;
  setFormError('');
  els.addBtn.focus();
}

els.addBtn.addEventListener('click', () => openForm(null));
els.cancelBtn.addEventListener('click', closeForm);

els.preset.addEventListener('change', () => {
  const preset = selectedPreset();
  if (preset.url) els.url.value = preset.url;
  // Nama mengikuti preset selama belum diketik sendiri jadi nama lain.
  const labels = currentState && Array.isArray(currentState.presets)
    ? currentState.presets.map((p) => p.label) : [];
  if (!els.name.value.trim() || labels.includes(els.name.value.trim())) {
    els.name.value = preset.id === 'custom' ? '' : preset.label;
  }
  if (preset.id === 'custom') els.url.focus();
});

els.form.addEventListener('submit', async (event) => {
  event.preventDefault();
  const input = { name: els.name.value, url: els.url.value };
  els.saveBtn.disabled = true;
  try {
    const result = editingId
      ? await window.bywanAgent.updateCustomAccount(editingId, input)
      : await window.bywanAgent.addCustomAccount(input);
    if (!result.ok) {
      setFormError(result.error || 'Agent tidak bisa disimpan.');
      return;
    }
    // Tambah baru: proses utama langsung membuka tab agent itu dan
    // menutup popup. Edit: kembali ke daftar dengan nama/URL baru.
    if (editingId) closeForm();
  } finally {
    els.saveBtn.disabled = false;
  }
});

els.deleteBtn.addEventListener('click', () => {
  els.deleteConfirm.hidden = false;
  els.deleteNoBtn.focus();
});
els.deleteNoBtn.addEventListener('click', () => {
  els.deleteConfirm.hidden = true;
  els.deleteBtn.focus();
});
els.deleteYesBtn.addEventListener('click', async () => {
  if (!editingId) return;
  els.deleteYesBtn.disabled = true;
  try {
    const result = await window.bywanAgent.deleteCustomAccount(
      editingId, els.deleteSession.checked);
    if (!result.ok) {
      setFormError(result.error || 'Agent tidak bisa dihapus.');
      return;
    }
    closeForm();
  } finally {
    els.deleteYesBtn.disabled = false;
  }
});

els.notificationsToggle.addEventListener('change', () => {
  window.bywanAgent.setNotifications(els.notificationsToggle.checked);
});
els.settingsClose.addEventListener('click', () => window.bywanAgent.closeOverlay());
els.backBtn.addEventListener('click', () => window.bywanAgent.nav('back'));
els.forwardBtn.addEventListener('click', () => window.bywanAgent.nav('forward'));
els.reloadBtn.addEventListener('click', () => window.bywanAgent.nav('reload'));
els.openSettingsBtn.addEventListener('click', () => window.bywanAgent.toggleOverlay('settings'));

document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') {
    // Di form, Esc kembali ke daftar dulu; di daftar, Esc menutup popup.
    if (formOpen && kind === 'agents') closeForm();
    else window.bywanAgent.closeOverlay();
    return;
  }
  // Sedang mengetik di form: Ctrl+angka/koma bukan shortcut tab.
  const tag = event.target && event.target.tagName;
  if (tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA') return;
  if (!event.ctrlKey || event.altKey || event.metaKey) return;
  if (event.key === ',') {
    event.preventDefault();
    window.bywanAgent.toggleOverlay('settings');
    return;
  }
  const index = Number(event.key) - 1;
  if (!currentState || index < 0 || index >= Math.min(currentState.accounts.length, 9)) return;
  event.preventDefault();
  window.bywanAgent.switchAccount(currentState.accounts[index].id);
});

// Update dari Pengaturan. Cek otomatis sekali saat app dibuka, diam kalau
// gagal; pemasangan hanya atas klik Update.
async function runCheckUpdate(silent) {
  els.checkUpdateBtn.disabled = true;
  if (!silent) els.updateStatus.textContent = 'Memeriksa update';
  try {
    const result = await window.bywanAgent.checkUpdate();
    if (!result.ok) {
      if (!silent) els.updateStatus.textContent = result.error;
      els.applyUpdateBtn.hidden = true;
      els.updateNotes.hidden = true;
      return;
    }
    if (result.status === 'available') {
      els.updateStatus.textContent = 'Update v' + result.manifest.version + ' tersedia.';
      els.applyUpdateBtn.hidden = false;
      els.applyUpdateBtn.textContent = 'Update ke v' + result.manifest.version;
      els.updateNotes.hidden = !result.manifest.notes;
      els.updateNotes.textContent = result.manifest.notes;
    } else {
      if (!silent) els.updateStatus.textContent = 'Sudah versi terbaru.';
      els.applyUpdateBtn.hidden = true;
      els.updateNotes.hidden = true;
    }
  } finally {
    els.checkUpdateBtn.disabled = false;
  }
}

els.checkUpdateBtn.addEventListener('click', () => runCheckUpdate(false));
els.applyUpdateBtn.addEventListener('click', async () => {
  els.applyUpdateBtn.disabled = true;
  els.checkUpdateBtn.disabled = true;
  els.updateStatus.textContent = 'Mengunduh dan memeriksa file update';
  const result = await window.bywanAgent.applyUpdate();
  if (result.ok) {
    els.updateStatus.textContent = result.message;
  } else {
    els.updateStatus.textContent = result.error;
    els.applyUpdateBtn.disabled = false;
    els.checkUpdateBtn.disabled = false;
  }
});

window.bywanAgent.onState(render);
window.bywanAgent.onOverlayKind((next) => {
  // Popup dibuka lagi selalu mulai dari daftar, bukan sisa form kemarin
  // (misalnya sesudah tambah agent yang langsung membuka tab barunya).
  if (next === 'agents' && formOpen) {
    formOpen = false;
    editingId = null;
    els.formView.hidden = true;
    els.listView.hidden = false;
    setFormError('');
  }
  showKind(next);
});
showKind(kind);
window.bywanAgent.getState().then((state) => { render(state); showKind(kind); });
runCheckUpdate(true);
