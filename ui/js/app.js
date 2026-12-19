// PrivaClean window. No innerHTML: every node is built with DOM calls (tests/ui/ui.test.js checks).
"use strict";
(function () {
  const TAURI = window.__TAURI__;
  const invoke = (cmd, args) => TAURI.core.invoke(cmd, args);
  const $ = (id) => document.getElementById(id);

  const CATS = ["location", "device", "time", "people", "software", "other"];
  const FORMAT_NAMES = { jpeg: "JPEG", png: "PNG", webp: "WebP", pdf: "PDF", docx: "Word", xlsx: "Excel", pptx: "PowerPoint", video: "Video", heic: "HEIC", avif: "AVIF", webm: "WebM" };

  const state = {
    settings: { theme: "system", language: "auto", output: "beside" },
    lang: "en",
    systemDark: null,
    files: [], // { path, name, size, status, scan, clean, error }
    selected: null,
    folder: null,
    busy: false,
    tech: false,
  };

  // ---------------------------------------------------------------- text
  function t(key, vars) {
    const dict = window.I18N[state.lang] || window.I18N.en;
    let s = dict[key] ?? window.I18N.en[key] ?? key;
    if (vars) for (const [k, v] of Object.entries(vars)) s = s.split(`{${k}}`).join(String(v));
    return s;
  }
  /** Singular/plural pair: `base` for n != 1, `base + "One"` for 1. */
  const tn = (base, n, vars) => (n === 1 ? t(base + "One", vars) : t(base, { n, ...vars }));

  function applyText() {
    document.documentElement.lang = state.lang;
    for (const el of document.querySelectorAll("[data-i18n]")) el.textContent = t(el.dataset.i18n);
    for (const el of document.querySelectorAll("[data-i18n-aria]")) {
      el.setAttribute("aria-label", t(el.dataset.i18nAria));
      el.title = t(el.dataset.i18nAria);
    }
  }

  function fmtSize(bytes) {
    const units = ["B", "KB", "MB", "GB"];
    let i = 0;
    let n = bytes;
    while (n >= 1024 && i < units.length - 1) { n /= 1024; i++; }
    const num = new Intl.NumberFormat(state.lang, { maximumFractionDigits: i === 0 ? 0 : 1 }).format(n);
    return `${num} ${units[i]}`;
  }

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }

  function errCode(e) {
    const code = e && typeof e === "object" && e.code ? e.code : "internal";
    return `err.${code}` in window.I18N.en ? code : "internal";
  }

  // ---------------------------------------------------------------- theme
  function resolvedDark() {
    if (state.settings.theme === "dark") return true;
    if (state.settings.theme === "light") return false;
    if (state.systemDark != null) return state.systemDark;
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  }

  function applyTheme() {
    const dark = resolvedDark();
    document.documentElement.dataset.theme = dark ? "dark" : "light";
    const btn = $("themeToggle");
    btn.dataset.i18nAria = dark ? "rail.toLight" : "rail.toDark";
    btn.setAttribute("aria-label", t(btn.dataset.i18nAria));
    btn.title = t(btn.dataset.i18nAria);
    $("themeIcon").setAttribute("href", dark ? "#i-sun" : "#i-moon");
    for (const r of document.querySelectorAll('input[name="theme"]')) r.checked = r.value === state.settings.theme;
  }

  async function saveSettings(patch) {
    const next = { ...state.settings, ...patch };
    try {
      state.settings = await invoke("save_settings", { settings: next });
    } catch (e) {
      state.settings = next; // keep the choice for this session even if the file can't be written
      showResult(t(`err.${errCode(e)}`), "bad");
    }
  }

  function pickLang() {
    const l = state.settings.language;
    if (l === "en" || l === "tr") return l;
    return (navigator.language || "en").toLowerCase().startsWith("tr") ? "tr" : "en";
  }

  // ---------------------------------------------------------------- files
  function file(path) { return state.files.find((f) => f.path === path); }

  function cleanable(f) {
    return f.status === "ready" && f.scan && !f.scan.error && f.scan.fields.length > 0;
  }

  async function addExpanded(expanded) {
    if (!expanded) return;
    const known = new Set(state.files.map((f) => f.path));
    const fresh = expanded.items
      .filter((i) => !known.has(i.path))
      .map((i) => ({ path: i.path, name: i.name, size: i.size, status: "scanning", scan: null, clean: null }));
    state.files.push(...fresh);
    $("truncated").hidden = !expanded.truncated;
    $("truncated").textContent = t("list.truncated", { n: "10000" });
    if (!state.selected && fresh.length) state.selected = fresh[0].path;
    render();
    await scanAll(fresh);
  }

  async function scanAll(list) {
    const queue = list.slice();
    const worker = async () => {
      while (queue.length) {
        const f = queue.shift();
        try {
          f.scan = await invoke("scan_file", { path: f.path });
        } catch (e) {
          f.scan = { format: "unknown", fields: [], warnings: [], error: errCode(e) };
        }
        if (file(f.path)) { f.status = "ready"; render(); }
      }
    };
    await Promise.all([worker(), worker(), worker()]);
  }

  // Errors the person can fix outside PrivaClean (a password, a file in the way, permissions), then retry.
  const RETRYABLE = new Set(["locked", "exists", "io", "busy", "internal"]);

  /** Checks a failed file again from scratch, so it can be cleaned once the cause is gone. */
  async function retry(f) {
    if (!f || state.busy) return;
    f.status = "scanning";
    f.clean = null;
    render();
    await scanAll([f]);
  }

  /** A file stopped by a cleaned copy already in its place can go again once the place to save changes. */
  function unblock() {
    const blocked = state.files.filter((f) => f.clean?.error === "exists");
    for (const f of blocked) { f.clean = null; f.status = "ready"; }
    if (blocked.length) showResult("", ""); // the "could not be cleaned" note no longer holds
  }

  async function addPaths(paths) {
    if (!paths || !paths.length) return; // safe during a clean: the batch was copied when it started
    try { await addExpanded(await invoke("add_paths", { paths })); } catch (e) { showResult(t(`err.${errCode(e)}`), "bad"); }
  }

  async function pick(folders) {
    try { await addExpanded(await invoke("pick_inputs", { folders })); } catch (e) { showResult(t(`err.${errCode(e)}`), "bad"); }
  }

  // ---------------------------------------------------------------- render
  function badge(f) {
    if (f.status === "scanning") return [t("badge.scanning"), "wait"];
    if (f.status === "cleaning") return [t("badge.cleaning"), "wait"];
    if (f.clean) {
      if (f.clean.error) return [t(`err.${f.clean.error}`), "bad"];
      if (f.clean.after.length) return [t("badge.kept", { n: f.clean.after.length }), "warn"];
      if (f.scan.warnings.length) return [t("badge.notes"), "warn"];
      return [t("badge.clean"), "ok"];
    }
    const s = f.scan;
    if (s.error) return [t(`err.${s.error}`), s.error === "unsupported" || s.error === "locked" || s.error === "signed" ? "na" : "bad"];
    if (s.fields.length) return [t("badge.found", { n: s.fields.length }), "found"];
    if (s.warnings.length) return [t("badge.notes"), "warn"];
    return [t("badge.none"), "ok"];
  }

  function cats(fields) {
    const present = new Set(fields.map((x) => x.category));
    return CATS.filter((c) => present.has(c));
  }

  function renderList() {
    const list = $("fileList");
    list.replaceChildren();
    const tpl = $("tRow").content;
    for (const f of state.files) {
      const row = tpl.firstElementChild.cloneNode(true);
      const main = row.querySelector(".row-main");
      main.setAttribute("aria-pressed", String(f.path === state.selected));
      if (f.path === state.selected) row.classList.add("sel");
      row.querySelector(".row-name").textContent = f.name;
      row.querySelector(".row-name").title = f.path;
      row.querySelector(".row-size").textContent = fmtSize(f.size);
      const dots = row.querySelector(".dots");
      const fields = f.clean ? f.clean.after : f.scan ? f.scan.fields : [];
      for (const c of cats(fields)) { const d = el("i"); d.dataset.cat = c; dots.append(d); }
      const [text, kind] = badge(f);
      const chip = row.querySelector(".chip");
      chip.textContent = text;
      chip.classList.add(kind);
      main.addEventListener("click", () => { state.selected = f.path; render(); });
      const x = row.querySelector(".row-x");
      x.setAttribute("aria-label", t("list.remove", { name: f.name }));
      x.title = x.getAttribute("aria-label");
      x.disabled = state.busy;
      x.addEventListener("click", () => {
        state.files = state.files.filter((g) => g !== f);
        if (state.selected === f.path) state.selected = state.files[0]?.path ?? null;
        render();
      });
      list.append(row);
    }
    const total = state.files.reduce((a, f) => a + f.size, 0);
    $("listBox").hidden = state.files.length === 0;
    $("listCount").textContent = state.files.length === 1 ? t("list.countOne", { size: fmtSize(total) }) : t("list.count", { n: state.files.length, size: fmtSize(total) });
    $("clearList").disabled = state.busy;
    const scanning = state.files.filter((f) => f.status === "scanning").length;
    $("dropBusy").hidden = scanning === 0;
    $("dropBusy").textContent = t("drop.checking", { n: scanning });
    $("drop").classList.toggle("busy", scanning > 0);
  }

  function stop(cat, big) {
    const li = el("li", big ? "stop big" : "stop");
    li.dataset.cat = cat;
    li.append(el("small", null, t(`cat.${cat}`)));
    return li;
  }

  function renderDetail() {
    const f = file(state.selected);
    $("intro").hidden = !!f;
    $("detail").hidden = !f;
    if (!f) return;
    $("dName").textContent = f.name;
    const s = f.scan;
    const meta = [FORMAT_NAMES[s?.format] || null, fmtSize(f.size)];
    if (s && !s.error && s.fields.length) meta.push(tn("find.count", s.fields.length));
    $("dMeta").textContent = meta.filter(Boolean).join(" · ");

    const route = $("dRoute");
    route.replaceChildren();
    route.classList.toggle("cleaned", !!(f.clean && !f.clean.error));
    $("dWarn").replaceChildren();
    $("dProof").hidden = true;
    $("dSaved").hidden = true;
    $("techRow").hidden = true;
    const msg = $("dMsg");
    msg.hidden = true;
    $("dRetry").hidden = true;
    msg.className = "msg";

    if (f.status === "scanning" || !s) { msg.hidden = false; msg.textContent = t("badge.scanning"); return; }
    const error = f.clean?.error || s.error;
    if (error) {
      msg.hidden = false;
      msg.classList.add(error === "unsupported" ? "na" : "bad");
      msg.textContent = t(`errLong.${error}`, { name: f.clean?.dest ? baseName(f.clean.dest) : f.name }); // dest = the file in the way
      $("dRetry").hidden = !RETRYABLE.has(error) || state.busy;
      if (!f.clean?.error) return;
    }
    // Warnings first: they stay in the file whatever else happens, so they are never hidden behind "clean".
    for (const w of s.warnings) $("dWarn").append(el("li", null, t(`warn.${w}`)));
    if (!s.fields.length) {
      if (!s.warnings.length) { msg.hidden = false; msg.classList.add("ok"); msg.textContent = t("find.none"); }
      return;
    }

    const stayed = new Set((f.clean?.after || []).map((x) => x.key));
    const done = f.clean && !f.clean.error;
    for (const c of cats(s.fields)) {
      const li = stop(c, c === "location");
      const ul = el("ul", "facts-list");
      for (const fld of s.fields.filter((x) => x.category === c)) {
        const item = el("li", done ? (stayed.has(fld.key) ? "kept" : "gone") : null);
        const lab = window.Labels.label(fld.key, state.lang);
        item.append(el("p", "fact-title", lab.title));
        if (fld.value) item.append(el("span", "fact-value", window.Labels.value(fld.key, fld.value, state.lang)));
        if (state.tech) item.append(el("code", "fact-key", fld.key));
        if (done) item.append(el("span", "fact-state", stayed.has(fld.key) ? t("find.stayed") : t("find.removed")));
        ul.append(item);
      }
      li.append(ul);
      route.append(li);
    }
    $("techRow").hidden = false;
    if (done) {
      $("dProof").hidden = f.clean.after.length > 0 || s.warnings.length > 0;
      if (f.clean.dest) {
        $("dSaved").hidden = false;
        $("dSavedName").textContent = t("find.savedAs", { name: baseName(f.clean.dest) });
      }
    }
  }

  function baseName(p) { return String(p).split(/[\\/]/).pop(); }

  function renderSave() {
    const out = state.settings.output;
    $("output").value = out;
    $("output").disabled = state.busy;
    const hint = $("outHint");
    hint.classList.toggle("danger", out === "overwrite");
    $("pickFolder").hidden = out !== "folder";
    $("pickFolder").disabled = state.busy;
    if (out === "beside") hint.textContent = t("out.besideHint");
    else if (out === "overwrite") hint.textContent = t("out.overwriteHint");
    else hint.textContent = state.folder ? t("out.folderHint", { folder: state.folder }) : t("out.folderNone");

    const btn = $("cleanBtn");
    const n = state.files.filter(cleanable).length;
    btn.classList.toggle("stop-mode", state.busy);
    if (state.busy) { btn.textContent = t("clean.cancel"); btn.disabled = false; return; }
    btn.disabled = n === 0;
    btn.textContent = n === 0 ? t("clean.nothing") : n === 1 ? t("clean.btnOne") : t("clean.btn", { n });
  }

  // Scans and clean events arrive per file; drawing once per frame keeps a 10,000-file list responsive.
  let frame = 0;
  function render() {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      renderList();
      renderDetail();
      renderSave();
    });
  }

  function showResult(text, kind) {
    const r = $("cleanResult");
    r.textContent = text;
    r.className = `result ${kind || ""}`;
  }

  // ---------------------------------------------------------------- clean
  function confirmOverwrite(n) {
    return new Promise((resolve) => {
      const d = $("confirm");
      $("confirmBody").textContent = t("confirm.body", { n });
      d.returnValue = "";
      d.addEventListener("close", () => resolve(d.returnValue === "ok"), { once: true });
      d.showModal();
    });
  }

  async function clean() {
    if (state.busy) { invoke("cancel"); return; }
    const todo = state.files.filter(cleanable);
    if (!todo.length) return;
    const out = $("output").value; // what the person sees and confirms is what Rust uses
    if (out === "folder" && !state.folder) { showResult(t("errLong.no_folder"), "bad"); return; }
    if (out === "overwrite" && !(await confirmOverwrite(todo.length))) return;

    state.busy = true;
    showResult("", "");
    for (const f of todo) f.status = "cleaning";
    render();
    try {
      const sum = await invoke("clean_files", { paths: todo.map((f) => f.path), output: out });
      const parts = [];
      if (sum.cleaned) parts.push(t("clean.done", { n: sum.cleaned }));
      if (sum.partial) parts.push(t("clean.kept", { n: sum.partial }));
      if (sum.failed) parts.push(t("clean.failed", { n: sum.failed }));
      showResult(parts.join(" "), sum.failed ? "bad" : sum.partial ? "warn" : "ok");
    } catch (e) {
      showResult(t(`errLong.${errCode(e)}`), "bad");
    } finally {
      for (const f of todo) if (f.status === "cleaning") f.status = "ready"; // stopped before reaching it
      state.busy = false;
      render();
    }
  }

  function onProgress({ payload }) {
    const f = file(payload.path);
    if (!f) return;
    f.clean = payload.result;
    f.status = "done";
    if (!f.clean.error) addSession(f, f.clean.dest);
    render();
  }

  function addSession(f, dest) {
    $("sessionEmpty").hidden = true;
    const li = el("li");
    const b = el("button", "session-item", t("session.cleaned", { name: dest ? baseName(dest) : f.name }));
    b.title = t("clean.reveal");
    b.addEventListener("click", () => invoke("reveal", { path: dest || f.path }).catch(() => {}));
    li.append(b);
    $("sessionList").prepend(li);
  }

  // ---------------------------------------------------------------- views
  function showView(v) {
    $("viewCheck").hidden = v !== "check";
    $("viewSettings").hidden = v !== "settings";
    for (const b of document.querySelectorAll(".nav-item")) {
      if (b.dataset.view === v) b.setAttribute("aria-current", "page");
      else b.removeAttribute("aria-current");
    }
  }

  function wire() {
    for (const b of document.querySelectorAll(".nav-item")) b.addEventListener("click", () => showView(b.dataset.view));
    $("addFiles").addEventListener("click", () => pick(false));
    $("addFolder").addEventListener("click", () => pick(true));
    $("clearList").addEventListener("click", () => { state.files = []; state.selected = null; showResult("", ""); render(); });
    $("cleanBtn").addEventListener("click", clean);
    $("dRetry").addEventListener("click", () => retry(file(state.selected)));
    $("tech").addEventListener("change", (e) => { state.tech = e.target.checked; renderDetail(); });
    $("dReveal").addEventListener("click", () => {
      const f = file(state.selected);
      if (f?.clean?.dest) invoke("reveal", { path: f.clean.dest }).catch(() => {});
    });
    $("output").addEventListener("change", async (e) => {
      await saveSettings({ output: e.target.value });
      if (e.target.value === "folder" && !state.folder) await pickFolder();
      unblock();
      render();
    });
    $("pickFolder").addEventListener("click", pickFolder);
    $("themeToggle").addEventListener("click", async () => {
      await saveSettings({ theme: resolvedDark() ? "light" : "dark" });
      applyTheme();
    });
    for (const r of document.querySelectorAll('input[name="theme"]')) {
      r.addEventListener("change", async () => { await saveSettings({ theme: r.value }); applyTheme(); });
    }
    $("language").addEventListener("change", async (e) => {
      await saveSettings({ language: e.target.value });
      state.lang = pickLang();
      applyText();
      applyTheme();
      render();
    });
    window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", applyTheme);
  }

  async function pickFolder() {
    try {
      const p = await invoke("pick_output_folder");
      if (p) { state.folder = p; unblock(); }
    } catch (e) { showResult(t(`err.${errCode(e)}`), "bad"); }
    render();
  }

  async function init() {
    wire();
    if (!TAURI) { applyText(); applyTheme(); render(); return; } // opened outside the app (design previews)
    try { state.settings = await invoke("get_settings"); } catch { /* defaults */ }
    try {
      const info = await invoke("app_info");
      state.systemDark = info.system_dark;
      $("version").textContent = t("rail.version", { v: info.version });
      $("setVersion").textContent = info.version;
    } catch { /* version stays blank */ }
    state.lang = pickLang();
    $("language").value = state.settings.language;
    applyText();
    applyTheme();
    render();

    await TAURI.event.listen("clean-progress", onProgress);
    // A signal only: the files wait in Rust's queue, so none are lost before this listener exists.
    await TAURI.event.listen("open-paths", takeQueued);
    await TAURI.event.listen("system-theme", (e) => { state.systemDark = e.payload; applyTheme(); });
    await TAURI.webview.getCurrentWebview().onDragDropEvent((ev) => {
      const type = ev.payload.type;
      $("drop").classList.toggle("over", type === "enter" || type === "over");
      if (type === "drop") { showView("check"); addPaths(ev.payload.paths); }
    });
    await takeQueued();
  }

  async function takeQueued() {
    try { await addExpanded(await invoke("take_launch_paths")); } catch (e) { showResult(t(`err.${errCode(e)}`), "bad"); }
  }

  document.addEventListener("DOMContentLoaded", init);
})();
