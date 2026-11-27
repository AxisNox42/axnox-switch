// UI only: renders state from Rust and forwards input. No business logic here.
const $ = (s) => document.querySelector(s);

// Account label colors are user data (identify accounts), taken from the
// series' existing hues so they sit on the dark glass theme.
const PALETTE = [
  [160, 180, 255], [143, 217, 176], [255, 214, 138], [255, 176, 103],
  [111, 168, 255], [255, 138, 138], [208, 168, 255], [200, 200, 210],
];
const rgb = (c) => `rgb(${c[0]},${c[1]},${c[2]})`;
const same = (a, b) => a && b && a[0] === b[0] && a[1] === b[1] && a[2] === b[2];

const st = {
  accounts: [],
  running: new Set(),
  selected: null,
  shortcutDir: '',
  shortcutDirCustom: false,
  storePath: '',
};

function errText(e) {
  return typeof e === 'string' ? e : (e && e.message) || String(e);
}
function showError(msg) {
  $('#errtext').textContent = msg;
  $('#errbar').hidden = false;
}
let toastTimer = null;
function toast(msg) {
  const t = $('#toast');
  t.textContent = msg;
  t.classList.add('show');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.remove('show'), 2600);
}
function fillAvatar(el, a) {
  el.style.setProperty('--c', rgb(a.color));
  el.textContent = '';
  if (a.avatar) {
    const im = new Image();
    im.src = a.avatar;
    im.alt = '';
    el.appendChild(im);
  } else {
    el.textContent = (a.name.trim()[0] || '?').toUpperCase();
  }
}
function ago(sec) {
  if (!sec) return '실행 기록 없음';
  const d = Math.max(0, Math.floor(Date.now() / 1000) - sec);
  if (d < 60) return '방금 실행';
  if (d < 3600) return `${Math.floor(d / 60)}분 전 실행`;
  if (d < 86400) return `${Math.floor(d / 3600)}시간 전 실행`;
  if (d < 86400 * 30) return `${Math.floor(d / 86400)}일 전 실행`;
  return `${new Date(sec * 1000).toLocaleDateString('ko-KR')} 실행`;
}
function fmtBytes(n) {
  if (n >= 1073741824) return `${(n / 1073741824).toFixed(1)} GB`;
  if (n >= 1048576) return `${(n / 1048576).toFixed(1)} MB`;
  return `${Math.round(n / 1024)} KB`;
}
const current = () => st.accounts.find((a) => a.id === st.selected) || null;

async function reload() {
  const s = await api.invoke('get_state');
  st.accounts = s.accounts;
  st.running = new Set(s.running);
  st.shortcutDir = s.shortcut_dir;
  st.shortcutDirCustom = s.shortcut_dir_custom;
  st.storePath = s.store_path;
  if (!current()) {
    let saved = null;
    try { saved = localStorage.getItem('selected'); } catch (_) {}
    st.selected = (st.accounts.find((a) => a.id === saved) || st.accounts[0] || {}).id || null;
  }
  render();
}

// ------------------------------------------------------------ render

const drag = { id: null };
async function moveCard(fromId, toId) {
  if (!fromId || fromId === toId) return;
  const from = st.accounts.findIndex((x) => x.id === fromId);
  const to = st.accounts.findIndex((x) => x.id === toId);
  if (from < 0 || to < 0) return;
  const [m] = st.accounts.splice(from, 1);
  st.accounts.splice(to, 0, m);
  renderList();
  try {
    await api.invoke('reorder_accounts', { ids: st.accounts.map((x) => x.id) });
  } catch (e) {
    showError(errText(e));
  }
}

function renderList() {
  const box = $('#grid');
  box.innerHTML = '';
  for (const a of st.accounts) {
    const running = st.running.has(a.id);
    const c = document.createElement('div');
    c.className = 'card lift acc' + (a.id === st.selected ? ' active' : '');
    c.style.setProperty('--c', rgb(a.color));
    c.title = a.memo ? `${a.name} — ${a.memo}` : a.name;
    c.draggable = true;
    c.dataset.id = a.id;
    c.innerHTML = '<div class="a-top"><span class="av"></span><div class="a-id"><div class="a-name"></div>' +
      '<div class="a-ago"></div></div>' +
      (running ? '<span class="pill work"><span class="dot live"></span>실행 중</span>' : '') +
      '</div><div class="a-memo"></div>' +
      '<div class="a-foot"><span class="pill kind"></span><button class="btn sm ' + (running ? 'danger' : 'primary') + '">' + ic(running ? 'stop' : 'play') + (running ? '중지' : '실행') + '</button></div>';
    fillAvatar(c.querySelector('.av'), a);
    c.querySelector('.a-name').textContent = a.name;
    c.querySelector('.a-ago').textContent = ago(a.last_launched);
    c.querySelector('.a-memo').textContent = a.memo || ' ';
    c.querySelector('.pill.kind').textContent = a.kind === 'profile' ? '프로필' : '기본 앱';
    c.querySelector('.a-foot .btn').onclick = (e) => { e.stopPropagation(); if (st.running.has(a.id)) openStop(a.id); else launch(a.id); };
    c.onclick = () => select(a.id, true);
    c.ondblclick = () => launch(a.id);
    c.ondragstart = (e) => { drag.id = a.id; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', a.id); c.classList.add('dragging'); };
    c.ondragend = () => { drag.id = null; document.querySelectorAll('.acc').forEach((x) => x.classList.remove('dragging', 'over')); };
    c.ondragover = (e) => { if (drag.id && drag.id !== a.id) { e.preventDefault(); c.classList.add('over'); } };
    c.ondragleave = () => c.classList.remove('over');
    c.ondrop = (e) => { e.preventDefault(); c.classList.remove('over'); moveCard(drag.id, a.id); };
    box.appendChild(c);
  }
  $('#acc-count').textContent = st.accounts.length ? `${st.accounts.length}개 계정` : '';
  const n = st.accounts.filter((a) => st.running.has(a.id)).length;
  $('#nav-status .dot').classList.toggle('live', n > 0);
  $('#nav-status-text').textContent = n ? `${n}개 실행 중` : '실행 중인 계정 없음';
}

function swatches(box, chosen, onPick) {
  box.innerHTML = '';
  PALETTE.forEach((c, i) => {
    const b = document.createElement('button');
    b.title = `색 ${i + 1}`;
    b.setAttribute('aria-label', `색 ${i + 1}`);
    b.style.setProperty('--c', rgb(c));
    b.className = same(c, chosen) ? 'on' : '';
    b.onclick = () => onPick(c);
    box.appendChild(b);
  });
}

function renderDetail() {
  const a = current();
  $('#empty').hidden = st.accounts.length > 0;
  $('#detail').hidden = !a;
  if (!a) $('#detail').classList.remove('open');
  if (!a) return;
  const isProfile = a.kind === 'profile';
  const running = st.running.has(a.id);

  fillAvatar($('#d-avatar'), a);
  fillAvatar($('#s-avatar'), a);
  $('#d-title').textContent = a.name;
  $('#d-sub').textContent = (isProfile ? '프로필' : '기본 앱') + ` · ${ago(a.last_launched)}` + (a.memo ? ` · ${a.memo}` : '');
  $('#btn-av-clear').hidden = !a.avatar;
  document.querySelector('.prof-only').hidden = !isProfile;
  if (document.activeElement !== $('#f-args')) $('#f-args').value = a.launch_args || '';
  if (isProfile && st.usageFor !== a.id) refreshUsage();
  $('#d-running').hidden = !running;
  $('#btn-stop').hidden = !running;
  $('#btn-launch').hidden = running;

  // Don't clobber what the user is typing.
  if (document.activeElement !== $('#f-name')) $('#f-name').value = a.name;
  if (document.activeElement !== $('#f-memo')) $('#f-memo').value = a.memo;
  swatches($('#f-colors'), a.color, (c) => saveAccount({ color: c }));

  $('#f-folder-row').hidden = !isProfile;
  $('#f-folder').textContent = a.profile_dir || '';
  $('#f-folder').title = a.profile_dir || '';

  $('#sc-name').textContent = a.shortcut_name;
  $('#sc-dir').textContent = st.shortcutDir;
  $('#sc-dir').title = st.shortcutDir;
  $('#btn-sc-desktop').hidden = !st.shortcutDirCustom;
  $('#sc-note').hidden = !isProfile;

  $('#adv-import').hidden = !isProfile;
}

async function refreshUsage() {
  const a = current();
  if (!a || a.kind !== 'profile') return;
  st.usageFor = a.id;
  st.usage = null;
  $('#s-usage').textContent = '계산 중…';
  try {
    const u = await api.invoke('profile_usage', { id: a.id });
    if (st.usageFor !== a.id) return;
    st.usage = u;
    $('#s-usage').textContent = `전체 ${fmtBytes(u.total)} · 캐시 ${fmtBytes(u.cache)}`;
  } catch (e) {
    $('#s-usage').textContent = '—';
  }
}

function render() {
  renderList();
  renderDetail();
}

function select(id, open = false) {
  if (open) $('#detail').classList.add('open');
  if (id === st.selected) return;
  flushEdits();
  st.selected = id;
  try { localStorage.setItem('selected', id); } catch (_) {}
  $('#f-link').value = '';
  $('#btn-relay').disabled = true;
  $('#f-name').blur();
  $('#f-memo').blur();
  render();
}

// ------------------------------------------------------------ actions

async function run(promise) {
  try {
    const msg = await promise;
    if (msg) toast(msg);
    return true;
  } catch (e) {
    showError(errText(e));
    return false;
  }
}

async function launch(id) {
  const ok = await run(api.invoke('launch_account', { id }));
  if (ok) reload();
  return ok;
}

let editTimer = null;
async function saveAccount(patch) {
  const a = current();
  if (!a) return;
  const next = { name: a.name, color: a.color, memo: a.memo, ...patch };
  if (!next.name.trim()) return; // keep the old name until something is typed
  Object.assign(a, next);
  renderList();
  renderDetail();
  try {
    await api.invoke('update_account', { id: a.id, name: next.name, color: next.color, memo: next.memo });
  } catch (e) {
    showError(errText(e));
  }
}
function scheduleEdit() {
  clearTimeout(editTimer);
  editTimer = setTimeout(flushEdits, 500);
}
function flushEdits() {
  clearTimeout(editTimer);
  editTimer = null;
  const a = current();
  if (!a) return;
  const name = $('#f-name').value;
  const memo = $('#f-memo').value;
  if (name !== a.name || memo !== a.memo) saveAccount({ name, memo });
}

// ------------------------------------------------------------ modals

function openModal(id) {
  $(id).hidden = false;
}
function closeModals() {
  document.querySelectorAll('.modal').forEach((m) => (m.hidden = true));
}

const add = { kind: 'profile', color: PALETTE[0], customDir: null };
let suggestTimer = null;
async function refreshAddFolder() {
  if (add.customDir) {
    $('#a-folder').textContent = add.customDir;
  } else {
    $('#a-folder').textContent = await api.invoke('suggest_profile_dir', { name: $('#a-name').value });
  }
  $('#a-folder').title = $('#a-folder').textContent;
  $('#a-folder-auto').hidden = !add.customDir;
}
function renderAdd() {
  document.querySelectorAll('#a-kind button').forEach((b) => b.classList.toggle('on', b.dataset.kind === add.kind));
  $('#a-folder-row').hidden = add.kind !== 'profile';
  $('#a-default-warn').hidden = !(add.kind === 'default' && st.accounts.some((a) => a.kind === 'default'));
  swatches($('#a-colors'), add.color, (c) => { add.color = c; renderAdd(); });
  $('#a-ok').disabled = !$('#a-name').value.trim();
}
function openAdd() {
  add.kind = 'profile';
  add.customDir = null;
  const used = st.accounts.map((a) => a.color);
  add.color = PALETTE.find((c) => !used.some((u) => same(u, c))) || PALETTE[st.accounts.length % PALETTE.length];
  $('#a-name').value = '';
  $('#a-memo').value = '';
  renderAdd();
  refreshAddFolder();
  openModal('#m-add');
  $('#a-name').focus();
}
async function confirmAdd() {
  const name = $('#a-name').value.trim();
  if (!name) return;
  try {
    const id = await api.invoke('add_account', {
      name,
      kind: add.kind,
      color: add.color,
      memo: $('#a-memo').value,
      profile_dir: add.kind === 'profile' ? add.customDir : null,
    });
    closeModals();
    st.selected = id;
    try { localStorage.setItem('selected', id); } catch (_) {}
    await reload();
    toast(`${name} 계정을 추가했습니다`);
  } catch (e) {
    showError(errText(e));
  }
}

let delFolder = false;
function openDelete() {
  const a = current();
  if (!a) return;
  delFolder = false;
  $('#del-title').textContent = `${a.name} 삭제`;
  $('#del-text').textContent = st.running.has(a.id)
    ? '이 계정의 Claude 창이 실행 중입니다. 먼저 창을 닫으세요.'
    : '이 계정을 목록에서 지웁니다.';
  const hasFolder = !!a.profile_dir;
  $('#del-folder-row').hidden = !hasFolder;
  $('#del-path').hidden = !hasFolder;
  $('#del-path').textContent = a.profile_dir || '';
  $('#del-folder').classList.remove('on');
  $('#del-ok').disabled = st.running.has(a.id);
  openModal('#m-del');
}
async function confirmDelete() {
  const a = current();
  if (!a) return;
  try {
    await api.invoke('delete_account', { id: a.id, delete_folder: delFolder });
    closeModals();
    st.selected = null;
    await reload();
    toast(`${a.name} 계정을 지웠습니다`);
  } catch (e) {
    showError(errText(e));
  }
}

let stopId = null;
function openStop(id) {
  const a = st.accounts.find((x) => x.id === id);
  if (!a) return;
  stopId = id;
  $('#stop-title').textContent = `${a.name} 실행 중지`;
  $('#stop-text').textContent = `${a.name} 계정의 Claude 창을 모두 종료합니다.`;
  openModal('#m-stop');
}

function openImport() {
  const a = current();
  if (!a) return;
  $('#imp-text').textContent = `기본 앱에 지금 로그인된 계정을 ${a.name} 프로필로 복사합니다. 기본 앱과 이 프로필의 Claude 창(트레이 포함)을 모두 닫은 뒤 진행하세요.`;
  openModal('#m-imp');
}

// ------------------------------------------------------------ boot

function bind() {
  $('#btn-min').onclick = () => api.win().minimize();
  $('#btn-max').onclick = () => api.win().toggleMaximize();
  $('#btn-close').onclick = () => api.win().close();
  $('#errclose').onclick = () => ($('#errbar').hidden = true);

  $('#btn-add').onclick = openAdd;
  $('#btn-stop').onclick = () => current() && openStop(current().id);
  $('#stop-ok').onclick = async () => {
    const id = stopId;
    closeModals();
    if (id) await run(api.invoke('stop_account', { id }));
  };
  $('#d-close').onclick = () => $('#detail').classList.remove('open');
  document.querySelectorAll('.nav .tab').forEach((t) => {
    t.onclick = () => {
      document.querySelectorAll('.nav .tab').forEach((x) => x.classList.toggle('active', x === t));
      $('#page-accounts').hidden = t.dataset.page !== 'accounts';
      $('#page-help').hidden = t.dataset.page !== 'help';
    };
  });
  $('#btn-launch').onclick = () => current() && launch(current().id);

  $('#f-name').oninput = scheduleEdit;
  $('#f-memo').oninput = scheduleEdit;
  $('#f-name').onblur = flushEdits;
  $('#f-memo').onblur = flushEdits;
  $('#f-name').onkeydown = $('#f-memo').onkeydown = (e) => { if (e.key === 'Enter') e.target.blur(); };

  $('#btn-open-folder').onclick = () => current() && run(api.invoke('open_profile_folder', { id: current().id }));
  $('#btn-sc-pick').onclick = async () => {
    const p = await api.invoke('pick_folder').catch((e) => showError(errText(e)));
    if (p && (await run(api.invoke('set_shortcut_dir', { path: p })))) reload();
  };
  $('#btn-sc-desktop').onclick = async () => {
    if (await run(api.invoke('set_shortcut_dir', { path: null }))) reload();
  };
  $('#btn-shortcut').onclick = () => current() && run(api.invoke('create_shortcut', { id: current().id }));

  // Login link: masked, never kept after sending.
  $('#f-link').oninput = () => ($('#btn-relay').disabled = !$('#f-link').value.trim());
  const relay = async () => {
    const a = current();
    const url = $('#f-link').value.trim();
    if (!a || !url) return;
    $('#f-link').value = '';
    $('#btn-relay').disabled = true;
    await run(api.invoke('relay_link', { id: a.id, url }));
  };
  $('#btn-relay').onclick = relay;
  $('#f-link').onkeydown = (e) => { if (e.key === 'Enter') relay(); };

  $('#btn-import').onclick = openImport;
  $('#imp-ok').onclick = async () => {
    const a = current();
    closeModals();
    if (a) await run(api.invoke('import_login', { id: a.id }));
  };
  $('#btn-delete').onclick = openDelete;

  $('#btn-av-pick').onclick = async () => {
    const a = current();
    if (!a) return;
    try {
      if (await api.invoke('set_avatar', { id: a.id })) reload();
    } catch (e) { showError(errText(e)); }
  };
  $('#btn-av-clear').onclick = async () => {
    const a = current();
    if (a && (await run(api.invoke('clear_avatar', { id: a.id })))) reload();
  };
  const saveArgs = async () => {
    const a = current();
    if (!a || $('#f-args').value.trim() === (a.launch_args || '')) return;
    a.launch_args = $('#f-args').value.trim();
    await run(api.invoke('set_launch_args', { id: a.id, args: a.launch_args }));
  };
  $('#f-args').onblur = saveArgs;
  $('#f-args').onkeydown = (e) => { if (e.key === 'Enter') e.target.blur(); };
  $('#btn-move').onclick = async () => {
    const a = current();
    if (!a) return;
    const p = await api.invoke('pick_folder').catch((e) => showError(errText(e)));
    if (p && (await run(api.invoke('move_profile_dir', { id: a.id, path: p })))) {
      st.usageFor = null;
      reload();
    }
  };
  $('#btn-usage').onclick = refreshUsage;
  $('#btn-cache').onclick = () => {
    const a = current();
    if (!a) return;
    $('#cache-text').textContent = st.usage
      ? `${a.name}의 캐시 ${fmtBytes(st.usage.cache)}를 지웁니다.`
      : `${a.name}의 캐시를 지웁니다.`;
    openModal('#m-cache');
  };
  $('#cache-ok').onclick = async () => {
    const a = current();
    closeModals();
    if (a && (await run(api.invoke('clear_cache', { id: a.id })))) refreshUsage();
  };
  $('#del-folder').onclick = () => {
    delFolder = !delFolder;
    $('#del-folder').classList.toggle('on', delFolder);
  };
  $('#del-ok').onclick = confirmDelete;

  $('#a-name').oninput = () => {
    renderAdd();
    clearTimeout(suggestTimer);
    suggestTimer = setTimeout(refreshAddFolder, 250);
  };
  $('#a-name').onkeydown = (e) => { if (e.key === 'Enter') confirmAdd(); };
  document.querySelectorAll('#a-kind button').forEach((b) => {
    b.onclick = () => { add.kind = b.dataset.kind; renderAdd(); };
  });
  $('#a-folder-pick').onclick = async () => {
    const p = await api.invoke('pick_folder').catch((e) => showError(errText(e)));
    if (p) { add.customDir = p; refreshAddFolder(); }
  };
  $('#a-folder-auto').onclick = () => { add.customDir = null; refreshAddFolder(); };
  $('#a-ok').onclick = confirmAdd;

  document.querySelectorAll('[data-close]').forEach((b) => (b.onclick = closeModals));
  document.querySelectorAll('.modal').forEach((m) => {
    m.addEventListener('mousedown', (e) => { if (e.target === m) closeModals(); });
  });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeModals(); });
}

async function boot() {
  hydrateIcons();
  bind();
  api.listen('running', (e) => {
    st.running = new Set(e.payload);
    render();
  });
  try {
    await reload();
  } catch (e) {
    showError(errText(e));
  }
}

boot();
