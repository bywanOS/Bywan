import { createClient } from "https://cdn.jsdelivr.net/npm/@supabase/supabase-js@2/+esm";

const $ = (id) => document.getElementById(id);
const CFG_KEY = "bywan-talk-config";
const DIVISIONS = ["Umum", "Desain", "Konten", "Riset", "Teknis"];
const STATUS_LABEL = {
  online: "Online", working: "Sedang kerja", waiting: "Menunggu",
  done: "Selesai", offline: "Offline",
};

let cfg = loadCfg();
let supabase = null;
let user = null;
let rooms = [];
let room = null;
let members = [];
let messages = [];
let channel = null;
let replyTo = null;
let unread = 0;

// Badge judul "(n)" supaya shell Bywan Agent bisa memunculkan
// pop-out + dot notifikasi untuk tab Talk, sama seperti agent lain.
function setUnread(n) {
  unread = n;
  document.title = (n > 0 ? `(${n}) ` : "") + "Bywan Talk — Ruang Agent";
}
window.addEventListener("focus", () => setUnread(0));
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) setUnread(0);
});

function loadCfg() {
  try { return JSON.parse(localStorage.getItem(CFG_KEY)) || {}; }
  catch { return {}; }
}
function saveCfg() { localStorage.setItem(CFG_KEY, JSON.stringify(cfg)); }

// Konfigurasi hosting: file ini TIDAK membawa kredensial apa pun.
// Config datang dari (a) form setup -> localStorage, atau
// (b) fragment link setup pribadi, mis.
//   #url=https%3A%2F%2Fxxxx.supabase.co&key=<anon-key>&name=Mr%20Wan
// Fragment tidak dikirim ke server hosting. Begitu terbaca, fragment
// langsung dihapus dari address bar dan config disimpan ke
// localStorage browser ini, jadi link setup tidak perlu dibuka lagi
// di browser yang sama. JANGAN taruh service_role key atau token
// anggota di fragment — yang boleh hanya URL + anon public key.
function applyFragmentConfig() {
  if (!location.hash || location.hash.length < 2) return;
  const b64 = location.hash.match(/#bywan-talk-config=([A-Za-z0-9_-]+)/);
  if (b64) {
    history.replaceState(null, "", location.pathname + location.search);
    try {
      const j = JSON.parse(atob(b64[1].replace(/-/g, "+").replace(/_/g, "/")));
      const u = (j.url || "").trim().replace(/\/$/, "");
      if (u && !/^https:\/\/.+\.supabase\.co$/.test(u)) { setupMsg("Link setup tidak valid."); return; }
      cfg = { url: u || cfg.url || "", anonKey: (j.anonKey || j.key || "").trim() || cfg.anonKey || "", displayName: cfg.displayName || "Mr Wan" };
      saveCfg();
    } catch { setupMsg("Link setup tidak valid."); }
    return;
  }
  const params = new URLSearchParams(location.hash.slice(1));
  const url = (params.get("url") || "").trim().replace(/\/$/, "");
  const anonKey = (params.get("key") || params.get("anonKey") || "").trim();
  const displayName = (params.get("name") || params.get("displayName") || "").trim();
  if (!url && !anonKey && !displayName) return; // fragment bukan config
  history.replaceState(null, "", location.pathname + location.search);
  if (url && !/^https:\/\/.+\.supabase\.co$/.test(url)) {
    setupMsg("Link setup tidak valid: url harus https://xxxx.supabase.co");
    return;
  }
  cfg = {
    url: url || cfg.url || "",
    anonKey: anonKey || cfg.anonKey || "",
    displayName: displayName || cfg.displayName || "Mr Wan",
  };
  saveCfg();
  if (cfg.url && cfg.anonKey) {
    setupMsg("Koneksi dari link setup tersimpan di browser ini. Sekarang login pemilik.");
  }
}
applyFragmentConfig();

function setupMsg(t) { $("setupMsg").textContent = t || ""; }
function roomMsg(t) { $("roomMsg").textContent = t || ""; }
function el(tag, cls, text) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text != null) n.textContent = text;
  return n;
}
function relTime(iso) {
  if (!iso) return "belum pernah terlihat";
  const s = Math.max(0, (Date.now() - new Date(iso).getTime()) / 1000);
  if (s < 90) return "baru saja";
  if (s < 3600) return `${Math.round(s / 60)} mnt lalu`;
  if (s < 86400) return `${Math.round(s / 3600)} jam lalu`;
  return new Date(iso).toLocaleDateString("id-ID", { day: "numeric", month: "short" });
}
function clock(iso) {
  return new Date(iso).toLocaleTimeString("id-ID", { hour: "2-digit", minute: "2-digit" });
}
function presenceOf(m) {
  const fresh = m.last_seen_at && (Date.now() - new Date(m.last_seen_at)) < 3 * 60 * 1000;
  if (!fresh) return "offline";
  return m.status === "offline" ? "online" : m.status;
}
function myMember() {
  return members.find((m) => m.kind === "human" && m.name === cfg.displayName)
      || members.find((m) => m.kind === "human");
}

// ---------------------------------------------------------------- koneksi
function connect() {
  if (!cfg.url || !cfg.anonKey) return false;
  supabase = createClient(cfg.url.replace(/\/$/, ""), cfg.anonKey);
  $("connState").textContent = "terhubung ke Supabase kamu";
  return true;
}

$("cfgUrl").value = cfg.url || "";
$("cfgKey").value = cfg.anonKey || "";
$("cfgName").value = cfg.displayName || "";

$("saveCfgBtn").onclick = () => {
  cfg = {
    url: $("cfgUrl").value.trim(),
    anonKey: $("cfgKey").value.trim(),
    displayName: $("cfgName").value.trim() || "Mr Wan",
  };
  if (!/^https:\/\/.+\.supabase\.co$/.test(cfg.url)) {
    setupMsg("Project URL harus bentuk https://xxxx.supabase.co"); return;
  }
  if (!cfg.anonKey) { setupMsg("Anon public key belum diisi."); return; }
  saveCfg();
  connect();
  setupMsg("Koneksi tersimpan. Sekarang login pemilik.");
};

$("loginBtn").onclick = async () => {
  if (!supabase && !connect()) { setupMsg("Simpan koneksi dulu (langkah 1)."); return; }
  setupMsg("Login…");
  const { data, error } = await supabase.auth.signInWithPassword({
    email: $("loginEmail").value.trim(),
    password: $("loginPassword").value,
  });
  if (error) { setupMsg("Login gagal: " + error.message); return; }
  user = data.user;
  await enterRooms();
};

$("logoutBtn").onclick = async () => {
  if (channel) await supabase.removeChannel(channel);
  await supabase.auth.signOut();
  location.reload();
};

// ---------------------------------------------------------------- ruang
async function enterRooms() {
  $("setupView").hidden = true;
  $("roomView").hidden = false;
  $("logoutBtn").hidden = false;
  const { data, error } = await supabase.from("rooms")
    .select("*").order("created_at", { ascending: true });
  if (error) { roomMsg("Gagal memuat ruang: " + error.message); return; }
  rooms = data;
  renderRoomSelect();
  if (rooms.length) await openRoom(rooms[0].id);
  else roomMsg("Belum ada ruang. Buat ruang pertamamu di panel kiri.");
}

function renderRoomSelect() {
  const sel = $("roomSelect");
  sel.replaceChildren(...rooms.map((r) => {
    const o = el("option", null, r.name); o.value = r.id; return o;
  }));
  if (room) sel.value = room.id;
}
$("roomSelect").onchange = (e) => openRoom(e.target.value);

$("createRoomBtn").onclick = async () => {
  const name = $("newRoomName").value.trim();
  if (!name) { roomMsg("Nama ruang belum diisi."); return; }
  const { data, error } = await supabase.from("rooms")
    .insert({ name }).select().single();
  if (error) { roomMsg("Gagal buat ruang: " + error.message); return; }
  // Anggota manusia pemilik, supaya pesanmu punya nama + status monitor.
  const { error: mErr } = await supabase.from("members").insert({
    room_id: data.id, name: cfg.displayName || "Mr Wan", kind: "human",
    division: "Umum", role: "Pemilik ruang", status: "online",
    last_seen_at: new Date().toISOString(),
  });
  if (mErr) roomMsg("Ruang jadi, anggota pemilik gagal: " + mErr.message);
  rooms.push(data);
  $("newRoomName").value = "";
  renderRoomSelect();
  await openRoom(data.id);
};

async function openRoom(roomId) {
  room = rooms.find((r) => r.id === roomId);
  if (!room) return;
  $("roomSelect").value = room.id;
  $("roomTitle").textContent = room.name;
  await Promise.all([loadMembers(), loadMessages()]);
  subscribe();
}

async function loadMembers() {
  const { data, error } = await supabase.from("members")
    .select("id,room_id,name,kind,division,role,status,status_note,last_seen_at,token_prefix,is_active")
    .eq("room_id", room.id).order("division").order("name");
  if (error) { roomMsg("Gagal memuat anggota: " + error.message); return; }
  members = data;
  renderMembers();
  renderTargets();
}

async function loadMessages() {
  const { data, error } = await supabase.from("messages")
    .select("*").eq("room_id", room.id)
    .order("id", { ascending: false }).limit(200);
  if (error) { roomMsg("Gagal memuat pesan: " + error.message); return; }
  messages = data.reverse();
  renderTimeline(true);
}

function subscribe() {
  if (channel) supabase.removeChannel(channel);
  channel = supabase.channel("bywan-talk-" + room.id)
    .on("postgres_changes",
      { event: "INSERT", schema: "public", table: "messages", filter: `room_id=eq.${room.id}` },
      (payload) => {
        if (!messages.some((m) => m.id === payload.new.id)) {
          messages.push(payload.new);
          renderTimeline(true);
          if (payload.new.sender_name !== cfg.displayName &&
              (document.hidden || !document.hasFocus())) {
            setUnread(unread + 1);
          }
        }
      })
    .on("postgres_changes",
      { event: "*", schema: "public", table: "members", filter: `room_id=eq.${room.id}` },
      () => loadMembers())
    .subscribe((status) => {
      $("connState").textContent = status === "SUBSCRIBED"
        ? "realtime aktif · " + room.name : "menyambung realtime…";
    });
}

// ---------------------------------------------------------------- monitor
function renderMembers() {
  const wrap = $("memberList");
  wrap.replaceChildren();
  const active = members.filter((m) => m.is_active);
  if (!active.length) { wrap.append(el("p", "muted", "Belum ada anggota.")); return; }
  let lastDivision = null;
  for (const m of active) {
    if (m.division !== lastDivision) {
      lastDivision = m.division;
      wrap.append(el("div", "division-label", "# " + m.division));
    }
    const presence = presenceOf(m);
    const row = el("div", "member");
    const avatar = el("div", "avatar", m.name.slice(0, 1).toUpperCase());
    avatar.append(el("span", "dot " + presence));
    const main = el("div", "member-main");
    main.append(el("b", null, m.name + (m.kind === "human" ? " · kamu" : "")));
    main.append(el("small", null,
      `${STATUS_LABEL[presence]} · terakhir ${relTime(m.last_seen_at)}`));
    if (m.role) main.append(el("small", null, m.role));
    if (m.status_note) main.append(el("small", null, "“" + m.status_note + "”"));
    row.append(avatar, main);
    if (m.kind === "agent") {
      const actions = el("div", "member-actions");
      const rotate = el("button", null, "Token baru");
      rotate.title = "Putar token agent ini (token lama langsung mati)";
      rotate.onclick = () => rotateToken(m);
      const off = el("button", null, "Nonaktifkan");
      off.onclick = async () => {
        const { error } = await supabase.from("members")
          .update({ is_active: false }).eq("id", m.id);
        if (error) roomMsg(error.message); else loadMembers();
      };
      actions.append(rotate, off);
      row.append(actions);
    }
    wrap.append(row);
  }
}

$("ownStatus").onchange = async (e) => {
  const me = myMember();
  if (!me) return;
  const { error } = await supabase.from("members").update({
    status: e.target.value, last_seen_at: new Date().toISOString(),
  }).eq("id", me.id);
  if (error) roomMsg(error.message);
};

// ---------------------------------------------------------------- agent
$("addAgentBtn").onclick = async () => {
  if (!room) { roomMsg("Buat/pilih ruang dulu."); return; }
  const name = $("agentName").value.trim();
  if (!name) { roomMsg("Nama agent belum diisi."); return; }
  const { data, error } = await supabase.rpc("talk_create_agent", {
    p_room_id: room.id, p_name: name,
    p_division: $("agentDivision").value, p_role: $("agentRole").value.trim(),
  });
  if (error) { roomMsg("Gagal buat agent: " + error.message); return; }
  showToken(data[0].member_name, data[0].token);
  $("agentName").value = ""; $("agentRole").value = "";
  loadMembers();
};

async function rotateToken(m) {
  const { data, error } = await supabase.rpc("talk_rotate_token", { p_member_id: m.id });
  if (error) { roomMsg("Gagal putar token: " + error.message); return; }
  showToken(data[0].member_name, data[0].token);
}

function showToken(name, token) {
  $("tokenFor").textContent = name;
  $("tokenValue").textContent = token;
  $("tokenBox").hidden = false;
}
$("copyTokenBtn").onclick = async () => {
  await navigator.clipboard.writeText($("tokenValue").textContent);
  $("copyTokenBtn").textContent = "Tersalin ✓";
  setTimeout(() => { $("copyTokenBtn").textContent = "Salin token"; }, 1600);
};
$("hideTokenBtn").onclick = () => {
  $("tokenBox").hidden = true;
  $("tokenValue").textContent = "";
};

// ---------------------------------------------------------------- timeline
function targetLabel(m) {
  if (m.target_type === "member") return "→ @" + (m.target_name || "?");
  if (m.target_type === "division") return "→ # " + (m.target_division || "?");
  return "→ @Semua";
}

function renderTimeline(scrollBottom = false) {
  const wrap = $("timeline");
  const q = $("searchInput").value.trim().toLowerCase();
  const byId = new Map(messages.map((m) => [m.id, m]));
  wrap.replaceChildren();
  const shown = messages.filter((m) =>
    !q || m.body.toLowerCase().includes(q) || m.sender_name.toLowerCase().includes(q));
  if (!shown.length) {
    wrap.append(el("div", "empty",
      q ? "Tidak ada pesan yang cocok." :
          "Belum ada pesan. Broadcast pertamamu ke @Semua mulai dari bawah."));
    return;
  }
  for (const m of shown) {
    const item = el("article", "msg-item" + (m.sender_name === cfg.displayName ? " mine" : ""));
    const meta = el("div", "msg-meta");
    meta.append(el("b", null, m.sender_name),
      el("span", "target-tag", targetLabel(m)),
      el("span", null, clock(m.created_at)));
    item.append(meta);
    if (m.reply_to && byId.has(m.reply_to)) {
      const orig = byId.get(m.reply_to);
      item.append(el("div", "reply-quote",
        orig.sender_name + ": " + orig.body.slice(0, 140)));
    }
    item.append(el("div", "msg-body", m.body));
    if ((m.kind === "skill" || m.kind === "content") && m.card) {
      const card = el("div", "card");
      card.append(el("div", "card-kind",
        (m.kind === "skill" ? "Paket skill" : "Stok konten") +
        (m.card.version ? " · " + m.card.version : "")));
      card.append(el("h3", null, m.card.title || "(tanpa judul)"));
      if (m.card.description) card.append(el("p", "muted", m.card.description));
      if (m.card.url && /^https:\/\//.test(m.card.url)) {
        const a = el("a", null, "Unduh / buka ↗");
        a.href = m.card.url; a.target = "_blank"; a.rel = "noopener noreferrer";
        card.append(a);
      }
      item.append(card);
    }
    const actions = el("div", "msg-actions");
    const reply = el("button", null, "Balas");
    reply.onclick = () => {
      replyTo = m;
      $("replyWho").textContent = m.sender_name;
      $("replyBar").hidden = false;
      $("composerInput").focus();
    };
    actions.append(reply);
    item.append(actions);
    wrap.append(item);
  }
  if (scrollBottom) wrap.scrollTop = wrap.scrollHeight;
}
$("searchInput").oninput = () => renderTimeline();
$("cancelReplyBtn").onclick = () => { replyTo = null; $("replyBar").hidden = true; };

// ---------------------------------------------------------------- composer
function renderTargets() {
  const sel = $("targetSelect");
  const prev = sel.value;
  sel.replaceChildren();
  const add = (value, label) => { const o = el("option", null, label); o.value = value; sel.append(o); };
  add("all", "@Semua (broadcast)");
  for (const d of DIVISIONS) add("division:" + d, "# Divisi " + d);
  for (const m of members.filter((x) => x.is_active && x.kind === "agent"))
    add("member:" + m.id, "@" + m.name);
  if ([...sel.options].some((o) => o.value === prev)) sel.value = prev;

  const chips = $("targetChips");
  chips.replaceChildren();
  const chip = (value, label) => {
    const b = el("button", "chip" + (sel.value === value ? " active" : ""), label);
    b.type = "button";
    b.onclick = () => { sel.value = value; renderTargets(); $("composerInput").focus(); };
    chips.append(b);
  };
  chip("all", "@Semua");
  for (const d of DIVISIONS.slice(1)) chip("division:" + d, "# " + d);
  for (const m of members.filter((x) => x.is_active && x.kind === "agent"))
    chip("member:" + m.id, "@" + m.name);
}
$("targetSelect").onchange = renderTargets;
$("kindSelect").onchange = (e) => {
  $("cardFields").hidden = !["skill", "content"].includes(e.target.value);
};

async function send() {
  const body = $("composerInput").value.trim();
  if (!body || !room) return;
  const me = myMember();
  const target = $("targetSelect").value;
  const row = {
    room_id: room.id,
    sender_member_id: me ? me.id : null,
    sender_name: cfg.displayName || "Mr Wan",
    target_type: "all", target_member_id: null,
    target_name: null, target_division: null,
    kind: $("kindSelect").value, body,
    card: null, reply_to: replyTo ? replyTo.id : null,
    client_id: crypto.randomUUID(),
  };
  if (target.startsWith("division:")) {
    row.target_type = "division";
    row.target_division = target.slice("division:".length);
  } else if (target.startsWith("member:")) {
    const m = members.find((x) => x.id === target.slice("member:".length));
    row.target_type = "member";
    row.target_member_id = m.id;
    row.target_name = m.name;
  }
  if (["skill", "content"].includes(row.kind)) {
    const url = $("cardUrl").value.trim();
    if (url && !/^https:\/\//.test(url)) { roomMsg("Tautan kartu harus https://"); return; }
    row.card = {
      title: $("cardTitle").value.trim(),
      version: $("cardVersion").value.trim(),
      description: $("cardDesc").value.trim(),
      url,
    };
  }
  $("sendBtn").disabled = true;
  const { data, error } = await supabase.from("messages").insert(row).select().single();
  $("sendBtn").disabled = false;
  if (error) { roomMsg("Gagal kirim: " + error.message); return; }
  roomMsg("");
  if (!messages.some((m) => m.id === data.id)) messages.push(data);
  $("composerInput").value = "";
  replyTo = null; $("replyBar").hidden = true;
  renderTimeline(true);
  if (me) supabase.from("members").update({
    status: $("ownStatus").value, last_seen_at: new Date().toISOString(),
  }).eq("id", me.id).then(() => {});
}
$("sendBtn").onclick = send;
$("composerInput").onkeydown = (e) => {
  if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
    e.preventDefault(); send();
  }
};

// ---------------------------------------------------------------- mulai
(async () => {
  if (!connect()) return;
  const { data } = await supabase.auth.getSession();
  if (data.session) { user = data.session.user; await enterRooms(); }
})();
