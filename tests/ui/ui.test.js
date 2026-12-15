// UI checks that need no browser: run with `node --test tests/ui/ui.test.js`.
"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const ROOT = path.join(__dirname, "..", "..");
const UI = path.join(ROOT, "ui");
const read = (p) => fs.readFileSync(path.join(UI, p), "utf8");

function load(file) {
  const sandbox = { window: {} };
  vm.runInNewContext(read(file), sandbox);
  return sandbox.window;
}
const I18N = () => load("js/i18n.js").I18N;
const LABELS = () => load("js/labels.js").Labels;

/** Every field key the Rust core can emit, read from its sources. */
function coreKeys() {
  const dir = path.join(ROOT, "crates/privaclean-core/src");
  const keys = new Set();
  for (const f of fs.readdirSync(dir)) {
    const src = fs.readFileSync(path.join(dir, f), "utf8");
    for (const m of src.matchAll(/Field::new\(\s*Category::\w+,\s*"([a-z_0-9]+)"/g)) keys.add(m[1]);
    for (const m of src.matchAll(/\(\s*(?:Tag::\w+|"[A-Za-z]+"),\s*Category::\w+,\s*"([a-z_]+)"\s*\)/g)) keys.add(m[1]);
  }
  return [...keys];
}

test("English and Turkish have exactly the same keys and placeholders", () => {
  const { en, tr } = I18N();
  assert.deepEqual(Object.keys(en).filter((k) => !(k in tr)), [], "missing in tr");
  assert.deepEqual(Object.keys(tr).filter((k) => !(k in en)), [], "missing in en");
  const vars = (s) => (s.match(/\{\w+\}/g) || []).sort().join();
  for (const k of Object.keys(en)) assert.equal(vars(tr[k]), vars(en[k]), k);
});

test("every i18n key used in HTML and JS exists", () => {
  const { en } = I18N();
  const used = new Set();
  for (const m of read("index.html").matchAll(/data-i18n(?:-aria)?="([^"]+)"/g)) used.add(m[1]);
  for (const m of read("js/app.js").matchAll(/\bt\("([a-z]+\.[A-Za-z_.0-9]+)"/g)) used.add(m[1]);
  assert.ok(used.size > 20);
  assert.deepEqual([...used].filter((k) => !(k in en)), []);
});

test("every error code from the app has a message", () => {
  const { en } = I18N();
  const rust = fs.readFileSync(path.join(ROOT, "src-tauri/src/files.rs"), "utf8");
  const codes = new Set([...rust.matchAll(/=> "([a-z_]+)",?\r?\n/g)].map((m) => m[1]).filter((c) => !["jpeg", "png", "webp", "pdf", "docx", "xlsx", "pptx", "video", "heic", "avif", "webm", "unknown", "location", "device", "time", "people", "software", "other", "comments", "tracked_changes", "hidden_sheets", "pdf_images", "video_gps_track"].includes(c)));
  codes.add("no_folder");
  codes.add("busy");
  assert.ok(codes.size >= 7, [...codes].join());
  for (const c of codes) assert.ok(`err.${c}` in en, `err.${c}`);
  for (const w of ["comments", "tracked_changes", "hidden_sheets", "pdf_images", "video_gps_track"]) assert.ok(`warn.${w}` in en, `warn.${w}`);
});

test("every field key the core emits has a plain label in both languages", () => {
  const L = LABELS();
  const keys = coreKeys();
  assert.ok(keys.length > 30, keys.join());
  for (const k of keys) {
    for (const lang of ["en", "tr"]) {
      const l = L.label(k, lang);
      assert.ok(l.known, `${lang}: no label for ${k}`);
      assert.ok(l.title.length > 2, `${lang}: ${k}`);
    }
  }
});

test("prefixed and unknown keys still read well", () => {
  const L = LABELS();
  const img = L.label("image1.jpeg: gps", "en");
  assert.match(img.title, /image1\.jpeg/);
  assert.match(img.title, /location/i);
  const raw = L.label("ImageNumber", "en");
  assert.equal(raw.known, false);
  assert.equal(raw.title, "Image number");
  assert.equal(L.label("app5", "tr").known, true);
});

test("camera settings read in Turkish, free text is never translated", () => {
  const L = LABELS();
  assert.equal(L.label("Flash", "tr").title, "Flaş");
  assert.equal(L.label("WhiteBalance", "tr").known, true);
  assert.equal(L.value("Flash", "not fired, auto", "tr"), "patlamadı, otomatik");
  assert.equal(L.value("MeteringMode", "pattern", "tr"), "matris");
  assert.equal(L.value("FNumber", "1.78", "tr"), "1.78");
  assert.equal(L.value("Flash", "not fired, auto", "en"), "not fired, auto");
  assert.equal(L.value("user_comment", "auto", "tr"), "auto");
  assert.equal(L.value("gps", "40.9819, 29.0257", "tr"), "40.9819, 29.0257");
  assert.equal(L.value("iptc", "present", "tr"), "Var");
});

test("no innerHTML/outerHTML/insertAdjacentHTML/eval anywhere in the UI", () => {
  for (const f of ["js/app.js", "js/i18n.js", "js/labels.js"]) {
    assert.doesNotMatch(read(f), /\.(inner|outer)HTML\s*=|insertAdjacentHTML|\beval\(|new Function\(|document\.write/, f);
  }
});

test("element ids are unique", () => {
  const ids = [...read("index.html").matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]);
  assert.deepEqual(ids.filter((x, i) => ids.indexOf(x) !== i), []);
});

test("the UI never sets inline styles (CSP blocks them)", () => {
  assert.doesNotMatch(read("index.html"), /\sstyle="/);
  assert.doesNotMatch(read("js/app.js"), /\.style\.(?!setProperty)|setAttribute\("style"/);
});

test("emptying the list doesn't use the clean verb (Turkish)", () => {
  const { tr } = I18N();
  assert.doesNotMatch(tr["list.clear"], /temizle/i);
});

test("the clean sends the output the window showed, so overwrite is never unconfirmed", () => {
  assert.match(read("js/app.js"), /invoke\("clean_files", \{ paths: [^}]*, output: out \}\)/);
});
