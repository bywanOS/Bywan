'use strict';

// Pop-out notifikasi di dekat tombol melayang. Klik membuka agent-nya;
// kalau didiamkan, proses utama menyembunyikannya lagi sesudah 4 detik.

let currentId = null;
let currentDownload = null;

window.bywanAgent.onState((state) => window.applyBywanTheme(state));
window.bywanAgent.getState().then((state) => window.applyBywanTheme(state));

window.bywanAgent.onPopout((payload) => {
  currentId = payload.id;
  currentDownload = payload.downloadId
    ? { id: payload.downloadId, state: payload.downloadState } : null;
  document.getElementById('popout-agent').textContent = payload.agentName;
  document.getElementById('popout-title').textContent = payload.title;
  const body = document.getElementById('popout-body');
  body.textContent = payload.body || '';
  body.hidden = !payload.body;
  document.getElementById('popout')
    .setAttribute('aria-label', 'Buka ' + payload.agentName + ': ' + payload.title);
});

document.getElementById('popout').addEventListener('click', () => {
  // Pop-out unduhan: selesai membuka file, progres/gagal membuka folder.
  if (currentDownload) {
    window.bywanAgent.openDownload(currentDownload.id,
      currentDownload.state === 'completed' ? 'file' : 'folder');
  } else if (currentId) {
    window.bywanAgent.switchAccount(currentId);
  }
});
