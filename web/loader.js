'use strict';
(() => {
  // set by build-web.sh: null = fetch from GitHub, otherwise the list of your own assets
  const LOCAL_ASSETS = null;

  let files, bases, BUCKET;
  if (LOCAL_ASSETS) {
    files = LOCAL_ASSETS.files;
    bases = [new URL('game-data/', document.baseURI).href];
    BUCKET = `cavestory-data-local-${LOCAL_ASSETS.version}`;
  } else {
    const { commit } = window.MANIFEST;
    files = window.MANIFEST.files;
    bases = [
      `https://cdn.jsdelivr.net/gh/doukutsu-rs/game-data@${commit}/`, //jsdelivr URL for the assets repo
      `https://raw.githubusercontent.com/doukutsu-rs/game-data/${commit}/`, // Fallback if jsdelivr doesn't work
    ];
    BUCKET = `cavestory-data-${commit.slice(0, 12)}`;
  }
  const SCOPE = 'cavestory-web:';
  const PATTERN = /^(Mod\d+_)?Profile\d*\.dat$/i;

  const $ = (id) => document.getElementById(id);
  const canvas = $('canvas');
  const notify = (text) => { $('status').textContent = text; $('overlay').hidden = !text; };

  // 720p
  function resize() {
    const view = $('view');
    const k = Math.min(view.clientWidth / 1280, view.clientHeight / 720);
    $('stage').style.transform = `scale(${k}) translate(-50%, -50%)`;
  }
  new ResizeObserver(resize).observe($('view'));

  // game data fetching
  let cache = null;
  let failures = 0;

  async function fetchBytes(url, size) {
    const abort = new AbortController();
    const timer = setTimeout(() => abort.abort(), 20000);
    try {
      const res = await fetch(url, { signal: abort.signal, cache: LOCAL_ASSETS ? 'no-cache' : 'default' });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data = new Uint8Array(await res.arrayBuffer());
      if (data.length !== size) throw new Error(`got ${data.length} bytes, expected ${size}`);
      return data;
    } finally {
      clearTimeout(timer);
    }
  }

  async function loadAsset(path, size) {
    const encoded = path.split('/').map(encodeURIComponent).join('/');
    const [primary, mirror] = bases; // there's no mirror for your own assets
    const key = primary + encoded;
    try {
      const hit = cache && await cache.match(key);
      if (hit) {
        const data = new Uint8Array(await hit.arrayBuffer());
        if (data.length === size) return data;
      }
    } catch (e) { console.warn('cache read failed', e); }

    // try the primary source first, if it keeps failing try the fallback first
    const sources = !mirror ? [primary] : failures < 4 ? [primary, mirror] : [mirror, primary];
    let data, lastError;
    for (const base of sources) {
      try {
        data = await fetchBytes(base + encoded, size);
        if (base === primary) failures = 0;
        break;
      } catch (e) {
        lastError = e;
        if (base === primary) failures++;
      }
    }
    if (!data) throw new Error(`${path}: ${lastError.message}`);

    // caching. If a QuotaExceededError happens, the game will keep going
    try {
      if (cache) await cache.put(key, new Response(data.slice()));
    } catch (e) {
      console.warn('not cached:', path, e.name);
    }
    return data;
  }

  async function loadAssets() {
    try {
      cache = await caches.open(BUCKET);
      for (const name of await caches.keys()) {
        if (name.startsWith('cavestory-data-') && name !== BUCKET) await caches.delete(name);
      }
    } catch (e) { console.warn('cache unavailable', e); }

    const out = new Array(files.length);
    let next = 0, done = 0, failed = null;
    await Promise.all(Array.from({ length: 12 }, async () => {
      while (next < files.length && !failed) {
        const i = next++;
        try {
          out[i] = [files[i][0], await loadAsset(...files[i])];
          notify(`Loading game data… ${++done} / ${files.length}`);
        } catch (e) { failed = e; }
      }
    }));
    if (failed) throw failed;
    return out;
  }

  // save storage
  // records are { data: Uint8Array | null (deleted), time: ms }.
  const encode = (bytes) => { let s = ''; for (const b of bytes) s += String.fromCharCode(b); return btoa(s); };
  const decode = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
  const isValid = (d) => d && d.length >= 0x600 && String.fromCharCode(...d.subarray(0, 4)) === 'Do04';

  const resolve = (req) => new Promise((ok, fail) => { req.onsuccess = () => ok(req.result); req.onerror = () => fail(req.error); });
  let connection = null;
  function connect() {
    connection ??= new Promise((ok, fail) => {
      const req = indexedDB.open('cavestory-web', 1);
      req.onupgradeneeded = () => req.result.createObjectStore('files');
      req.onsuccess = () => ok(req.result);
      req.onerror = () => fail(req.error);
      req.onblocked = () => fail(new Error('IndexedDB blocked'));
    });
    return connection;
  }

  async function writeIndexed(name, record) {
    try {
      const tx = (await connect()).transaction('files', 'readwrite');
      tx.objectStore('files').put(record, name);
      await new Promise((ok, fail) => { tx.oncomplete = ok; tx.onerror = tx.onabort = () => fail(tx.error); });
      return true;
    } catch (e) { console.warn('IndexedDB write failed:', name, e && e.name); return false; }
  }

  async function readIndexed() {
    const out = new Map();
    try {
      const store = (await connect()).transaction('files').objectStore('files');
      const [keys, values] = await Promise.all([resolve(store.getAllKeys()), resolve(store.getAll())]);
      keys.forEach((k, i) => out.set(k, values[i]));
    } catch (e) { console.warn('IndexedDB read failed', e); }
    return out;
  }

  function writeLocal(name, record) {
    try {
      localStorage.setItem(SCOPE + name, JSON.stringify({ t: record.time, d: record.data && encode(record.data) }));
      return true;
    } catch (e) { console.warn('localStorage write failed:', name, e.name); return false; }
  }

  function readLocal() {
    const out = new Map();
    try {
      for (const key of Object.keys(localStorage)) {
        if (!key.startsWith(SCOPE)) continue;
        try {
          const v = JSON.parse(localStorage.getItem(key));
          out.set(key.slice(SCOPE.length), { time: v.t, data: v.d === null ? null : decode(v.d) });
        } catch (e) { console.warn('bad entry', key); }
      }
    } catch (e) { console.warn('localStorage unavailable', e); }
    return out;
  }

  // Profile*.dat left on this origin by something else (another port, IDBFS, a manual import).
  async function scanExternal() {
    const out = new Map();
    const add = (path, data) => {
      const name = String(path).split(/[\/:]/).pop();
      if (PATTERN.test(name) && isValid(data) && !out.has(name)) out.set(name, { data, time: 0 });
    };
    try {
      for (const key of Object.keys(localStorage)) {
        if (key.startsWith(SCOPE) || !PATTERN.test(key.split(/[\/:]/).pop())) continue;
        const value = localStorage.getItem(key);
        try {
          add(key, value.startsWith('Do04') ? Uint8Array.from(value, (c) => c.charCodeAt(0))
            : value.startsWith('[') ? Uint8Array.from(JSON.parse(value)) : decode(value));
        } catch (e) { /* not a format that can be understood */ }
      }
    } catch (e) { /* no localstorage */ }
    try {
      for (const { name } of await indexedDB.databases()) {
        if (name === 'cavestory-web') continue;
        const other = await resolve(indexedDB.open(name));
        for (const storeName of other.objectStoreNames) {
          const store = other.transaction(storeName).objectStore(storeName);
          for (const key of await resolve(store.getAllKeys())) {
            if (typeof key !== 'string' || !PATTERN.test(key.split(/[\/:]/).pop())) continue;
            const v = await resolve(other.transaction(storeName).objectStore(storeName).get(key));
            const raw = v && (v.contents || v.data || v);
            if (raw instanceof ArrayBuffer) add(key, new Uint8Array(raw));
            else if (ArrayBuffer.isView(raw)) add(key, new Uint8Array(raw.buffer, raw.byteOffset, raw.byteLength));
          }
        }
        other.close();
      }
    } catch (e) { console.warn('could not scan other databases', e); }
    return out;
  }

  // Newest record per file across IndexedDB and localStorage then foreign saves
  async function readStore() {
    const merged = await readIndexed();
    for (const [name, record] of readLocal()) {
      if (!merged.has(name) || record.time > merged.get(name).time) merged.set(name, record);
    }
    for (const [name, record] of await scanExternal()) if (!merged.has(name)) merged.set(name, record);
    return merged;
  }

  let ready = false;
  let locked = false; // set to true when the user uploads a save, so the game cant overwrite it
  const digests = new Map(); // name ------> digest of what was last persisted

  function readMemory() {
    const out = new Map();
    if (!ready) return out;
    for (const name of Module.FS.readdir('/user')) {
      if (name === '.' || name === '..') continue;
      const stat = Module.FS.stat(`/user/${name}`);
      if (Module.FS.isFile(stat.mode)) out.set(name, { data: Module.FS.readFile(`/user/${name}`), time: Date.now() });
    }
    return out;
  }

  const digest = (data) => { let h = 2166136261; for (const b of data) h = Math.imul(h ^ b, 16777619); return `${data.length}:${h >>> 0}`; };

  let queue = Promise.resolve();
  function persist(name, record) {
    const local = writeLocal(name, record);
    const indexed = queue.then(() => writeIndexed(name, record));
    queue = indexed;
    return indexed.then((ok) => ok || local);
  }

  function flush() {
    if (locked || !ready) return;
    const now = readMemory();
    for (const [name, record] of now) {
      const sig = digest(record.data);
      if (digests.get(name) === sig) continue;
      digests.set(name, sig);
      persist(name, record);
    }
    for (const name of [...digests.keys()]) {
      if (!now.has(name)) { digests.delete(name); persist(name, { data: null, time: Date.now() }); }
    }
  }

  // export/import
  async function exportData(name) {
    flush();
    const data = readMemory().get(name)?.data ?? (await readStore()).get(name)?.data;
    if (!data) { alert('This slot has no save yet, save at a checkpoint area first.'); return refocus(); }
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([data], { type: 'application/octet-stream' }));
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
    refocus();
  }

  const pressed = new Map();
  canvas.addEventListener('keydown', (e) => pressed.set(e.code, e));
  canvas.addEventListener('keyup', (e) => pressed.delete(e.code));

  function openImport(slots) {
    // The dialog takes focus, so release pressed keys or the game would keep seeing them pressed.
    for (const e of pressed.values()) canvas.dispatchEvent(new KeyboardEvent('keyup', e));
    pressed.clear();
    $('import-error').textContent = '';
    $('slot').replaceChildren(...slots.map(([name, used], i) =>
      new Option(`Slot ${i + 1} (${used ? 'in use, will be replaced if you select this option' : 'empty'})`, name)));
    const free = slots.findIndex(([, used]) => !used);
    $('slot').selectedIndex = Math.max(free, 0);
    if (!$('import-dialog').open) $('import-dialog').showModal();
    $('browse').focus();
  }

  async function importFile(file, name) {
    const data = new Uint8Array(await file.arrayBuffer());
    if (!isValid(data)) { $('import-error').textContent = `${file.name} is not a valid Cave Story save file.`; return; }
    flush();
    locked = true;
    Module.FS.writeFile(`/user/${name}`, data);
    digests.set(name, digest(data));
    const durable = await persist(name, { data, time: Date.now() });
    $('import-dialog').close();
    if (durable) {
      try { sessionStorage.setItem(SCOPE + 'autostart', '1'); } catch (e) {}
      location.reload();
    } else {
      locked = false;
      Module._host_reset();
      refocus();
    }
  }

  const refocus = () => canvas.focus({ preventScroll: true });

  $('browse').onclick = () => $('picker').click();
  $('cancel').onclick = () => $('import-dialog').close();
  $('import-dialog').addEventListener('close', refocus);
  $('picker').onchange = async () => { const file = $('picker').files[0]; $('picker').value = ''; if (file) await importFile(file, $('slot').value); };
  canvas.addEventListener('pointerdown', refocus);
  // handle lost game focus
  addEventListener('keydown', () => { if (ready && document.activeElement === document.body) refocus(); });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());

  window.host = {
    flush: () => setTimeout(flush, 0),
    exportData,
    importData: openImport,
    exit: () => notify('The game has closed, reload the page to play again'),
  };

  // starting the game
  function loadRuntime() {
    return new Promise((ok, fail) => {
      window.Module = {
        canvas,
        print: (t) => console.log(t),
        printErr: (t) => console.warn(t),
        onRuntimeInitialized: ok,
        onAbort: (why) => { notify('The game crashed, reload the page to restart (' + why + ')'); fail(new Error(why)); },
      };
      const script = document.createElement('script');
      script.src = 'doukutsu-rs.js';
      script.onerror = () => fail(new Error('could not load the engine'));
      document.body.appendChild(script);
    });
  }

  function start() {
    $('play').hidden = true;
    notify('');
    refocus();
    Module.callMain([]);
    setInterval(flush, 1000);
    addEventListener('pagehide', flush);
    document.addEventListener('visibilitychange', flush);
  }

  (async () => {
    const [data, stored] = await Promise.all([loadAssets(), readStore(), loadRuntime()]);
    const FS = Module.FS;
    FS.mkdir('/data');
    FS.mkdir('/user');
    for (const [path, bytes] of data) {
      const parts = path.split('/');
      let dir = '/data';
      for (const part of parts.slice(0, -1)) {
        dir += '/' + part;
        if (!FS.analyzePath(dir).exists) FS.mkdir(dir);
      }
      FS.writeFile(`/data/${path}`, bytes);
    }
    for (const [name, record] of stored) {
      if (!record.data || name.includes('/')) continue;
      FS.writeFile(`/user/${name}`, record.data);
    }
    ready = true;

    let resume = false;
    try {
      resume = sessionStorage.getItem(SCOPE + 'autostart') === '1';
      sessionStorage.removeItem(SCOPE + 'autostart');
    } catch (e) { /* ignore */ }
    if (resume) return start();
    notify('');
    $('overlay').hidden = false;
    $('play').hidden = false;
    $('play').onclick = start;
    $('play').focus();
  })().catch((e) => {
    console.error(e);
    notify(`Could not start: ${e.message}. Check your connection and reload.`);
  });
})();
