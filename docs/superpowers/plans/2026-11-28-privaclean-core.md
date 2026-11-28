# PrivaClean Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The `privaclean-core` Rust library: detect a file's format, list the hidden data it carries in plain categories, and write a cleaned copy that looks identical, then prove it by rescanning.

**Architecture:** One workspace (`Cargo.toml` at repo root) shaped like PrivaVault's. This plan builds only `crates/privaclean-core`; the Tauri app, UI, CLI, context menus and packaging are plan 2, which consumes `scan()` and `clean()` below. Each format is a module with a pure `scan(&[u8]) -> Result<Scan>` and `clean(&[u8]) -> Result<Vec<u8>>`; `lib.rs` adds file I/O, limits, atomic writes and the rescan.

**Tech Stack:** Rust 2021, `img-parts` (JPEG/PNG/WebP segments), `kamadak-exif` (EXIF reading), `lopdf` (PDF), `zip` + `quick-xml` (Office), `flate2` (bundled place list), `thiserror`. Dev: `image` (encode fixtures, decode for pixel equality), `crc32fast`, `tempfile`.

**Spec:** `docs/superpowers/specs/2026-11-28-privaclean-design.md`

## Global Constraints

- `rust-version = "1.90"`, edition 2021, license MIT, workspace version `0.1.0`, repository `https://github.com/TNFX1/PrivaClean`.
- No network access anywhere in the core crate.
- Never panic on input: malformed files return `Error::Malformed`, never crash (fuzzed in Task 10).
- Images are never re-encoded: cleaned pixels must decode identical to the original's.
- Kept on purpose: ICC/colour chunks and the JPEG Orientation tag (as a one-tag EXIF).
- Unsupported in 1.0, reported not skipped: video (MP4/MOV/WebM) and HEIC/HEIF.
- Default output never overwrites: `clean()` refuses an existing `dest` unless `overwrite` is true.
- Input size limit 512 MiB; Office decompressed total limit 1 GiB and per-entry ratio limit 200:1.

## Review Focus

1. iPhone/Android JPEGs with an MPF APP2 segment and secondary images after EOI (portrait depth maps carry their own EXIF) — expect them removed too. Test in Task 4.
2. Office zip bombs and huge entries — expect `Error::TooLarge`, no OOM. Test in Task 8.
3. A file with nothing to remove — expect an empty scan and a cleaned copy that still opens. Tests in Tasks 4, 7, 8.
4. `dest` equal to the source path, or already existing — expect refusal unless `overwrite`, and an atomic replace when it is set. Test in Task 9.
5. Paths with Turkish characters and spaces (`Belgeler/Ağustos fotoğrafı.jpg`) — expect normal operation. Test in Task 9.

---

### Task 1: Workspace, model types and format detection

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `LICENSE` (MIT, "PrivaApps"), `rustfmt.toml` (copy PrivaVault's), `crates/privaclean-core/Cargo.toml`, `crates/privaclean-core/src/lib.rs`, `src/model.rs`, `src/detect.rs`
- Test: `crates/privaclean-core/tests/detect.rs`

**Interfaces:**
- Produces (`model.rs`, re-exported from `lib.rs`):
  - `enum Format { Jpeg, Png, Webp, Pdf, Docx, Xlsx, Pptx, Video, Heic, Unknown }` with `fn is_supported(self) -> bool`
  - `enum Category { Location, Device, Time, People, Software, Other }`
  - `struct Field { pub category: Category, pub key: String, pub value: String }` (key is a stable English id like `"gps"`, `"camera_model"`, `"author"`; the UI translates it)
  - `enum Warning { OfficeComments, TrackedChanges, HiddenSheets, PdfEmbeddedImages }`
  - `struct Scan { pub fields: Vec<Field>, pub warnings: Vec<Warning> }`
  - `struct Report { pub format: Format, pub before: Scan, pub after: Option<Scan> }`
  - `enum Error { Io(std::io::Error), Malformed(String), Locked, TooLarge, Unsupported(Format), Exists(PathBuf) }`, `type Result<T>`
- Produces (`detect.rs`): `fn detect(bytes: &[u8]) -> Format`

- [ ] **Step 1: Write failing tests** `detect_by_magic`: `FF D8 FF` → Jpeg; `89 50 4E 47 0D 0A 1A 0A` → Png; `RIFF....WEBP` → Webp; `%PDF-` → Pdf; zip whose `[Content_Types].xml` mentions `wordprocessingml` / `spreadsheetml` / `presentationml` → Docx / Xlsx / Pptx; ISO-BMFF `ftyp` with brand `heic`/`heix`/`mif1` → Heic, with `isom`/`mp42`/`qt  ` → Video; `1A 45 DF A3` → Video; `D0 CF 11 E0` → Unknown; empty → Unknown.
- [ ] **Step 2: Run** `cargo test -p privaclean-core --test detect` — expect compile failure.
- [ ] **Step 3: Implement the types and `detect`.** Office detection reads only the zip's `[Content_Types].xml` (zip crate, entry size capped at 1 MiB).
- [ ] **Step 4: Run** the test — expect PASS.
- [ ] **Step 5: Commit** — first `git init -b main` in `~/Projeler/PrivaClean` (the spec and this plan go in the same commit), then `feat(core): workspace, model types, format detection`. No Claude attribution trailers (user rule).

### Task 2: EXIF to fields

**Files:**
- Create: `crates/privaclean-core/src/exif.rs`, `tests/common/mod.rs` (fixture builders, used by later tasks too)
- Test: `crates/privaclean-core/tests/exif.rs`

**Interfaces:**
- Produces: `fn exif_fields(tiff: &[u8]) -> Result<Vec<Field>>`; `fn orientation(tiff: &[u8]) -> Option<u16>`; `fn minimal_exif(orientation: u16) -> Vec<u8>` (a big-endian TIFF blob with IFD0 holding only tag 0x0112, no `Exif\0\0` prefix).
- Produces (test helper): `common::exif_blob(make: &str, model: &str, taken: &str, gps: Option<(f64, f64)>, orientation: u16) -> Vec<u8>` writing a valid TIFF with IFD0, Exif IFD and GPS IFD; `common::app1(tiff) -> Vec<u8>` adds the `Exif\0\0` header.

- [ ] **Step 1: Failing tests.** `fields_by_category`: blob with make `"Apple"`, model `"iPhone 15 Pro"`, taken `"2026:11:12 21:43:10"`, gps `(41.0082, 28.9784)` gives fields Device/`camera_make`=`Apple`, Device/`camera_model`=`iPhone 15 Pro`, Time/`taken`=`2026-11-12 21:43`, Location/`gps`=`41.0082, 28.9784`. `orientation_read`: orientation 6 → `Some(6)`. `minimal_roundtrip`: `exif_fields(&minimal_exif(6))` is empty and `orientation(&minimal_exif(6)) == Some(6)`. `garbage_is_error`: `exif_fields(b"nope")` is `Err(Malformed)`.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** with `kamadak-exif`. Category map: Make/Model/LensModel/BodySerialNumber/CameraOwnerName/LensSerialNumber → Device (owner name → People); DateTime*/OffsetTime* → Time; GPS* → one Location `gps` field in decimal degrees (4 places), plus `gps_altitude`; Artist/Copyright → People; Software/HostComputer → Software; anything else → Other with the tag name as key. Orientation, resolution, colour-space and pixel-dimension tags are not reported (not personal).
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(core): read EXIF into categories`

### Task 3: Nearest town, offline

**Files:**
- Create: `tools/make_places.py`, `crates/privaclean-core/data/places.tsv.gz` (generated, committed), `crates/privaclean-core/src/geo.rs`, `crates/privaclean-core/data/NOTICE` (GeoNames, CC BY 4.0)
- Test: `crates/privaclean-core/tests/geo.rs`

**Interfaces:**
- Produces: `fn nearest_place(lat: f64, lon: f64) -> Option<String>` returning `"Istanbul, TR"` style text, `None` when nothing lies within 50 km.
- Consumes: none. Task 2's `gps` field gains a sibling Location field `place` when this returns `Some` (wire it in `exif.rs`).

- [ ] **Step 1: Failing tests.** `(41.0082, 28.9784)` → `Some("Istanbul, TR")`; `(39.9334, 32.8597)` → `Some("Ankara, TR")`; `(0.0, -160.0)` (open Pacific) → `None`; and in `tests/exif.rs` the Task 2 fixture now also yields Location/`place`=`Istanbul, TR`.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Write `tools/make_places.py`** (downloads `https://download.geonames.org/export/dump/cities15000.zip`, keeps name, country code, lat, lon, rounds coordinates to 3 places, writes gzip TSV) and run it once. **Implement `geo.rs`:** decompress the `include_bytes!` data once into a `OnceLock<Vec<Place>>`, linear scan with haversine distance (about 30k rows; fast enough, no index).
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(core): offline nearest-town lookup (GeoNames CC BY 4.0)`

### Task 4: JPEG

**Files:**
- Create: `crates/privaclean-core/src/jpeg.rs`
- Test: `crates/privaclean-core/tests/jpeg.rs`

**Interfaces:**
- Consumes: `exif_fields`, `orientation`, `minimal_exif` (Task 2).
- Produces: `fn scan(bytes: &[u8]) -> Result<Scan>`; `fn clean(bytes: &[u8]) -> Result<Vec<u8>>`.

- [ ] **Step 1: Failing tests** (fixtures: a 16×8 image encoded with `image`, then segments inserted by a `common::jpeg_with(segments)` helper):
  - `removes_everything_personal`: APP1 EXIF (Task 2 blob, orientation 6) + APP1 XMP (`http://ns.adobe.com/xap/1.0/\0<x:xmpmeta>…Author…`) + APP13 + COM `"secret"` → after `clean`, `scan` is empty and the bytes contain neither `iPhone`, `secret` nor `xmpmeta`.
  - `pixels_identical`: decoded RGB of original and cleaned are equal.
  - `orientation_kept`: cleaned file's EXIF orientation is 6.
  - `icc_kept`: an APP2 `ICC_PROFILE` segment survives byte-for-byte.
  - `mpf_and_trailer_removed`: APP2 `MPF\0` segment plus a second JPEG (with its own EXIF) appended after EOI → both gone; cleaned file ends at the first EOI.
  - `nothing_to_remove`: plain image → empty scan; `clean` output decodes identical.
  - `truncated_is_error`: first 20 bytes only → `Err(Malformed)`.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement** with `img_parts::jpeg::Jpeg`: drop APP1 (both kinds), APP3–APP15, COM, APP2 `MPF`; keep APP0, APP2 `ICC_PROFILE`, and image segments; insert one APP1 `Exif\0\0` + `minimal_exif(o)` when the source had an orientation other than 1; truncate after the first EOI. `scan` reports EXIF fields, XMP as People/`xmp` (value: first `dc:creator`/`xmp:CreatorTool` found, else `"present"`), IPTC as Other/`iptc`, COM as Other/`comment`, MPF as Other/`extra_images`.
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(core): JPEG scan and lossless clean`

### Task 5: PNG

**Files:** Create `crates/privaclean-core/src/png.rs`; Test `crates/privaclean-core/tests/png.rs`

**Interfaces:** Produces `png::scan`, `png::clean` with Task 4's signatures. Consumes `exif_fields`.

- [ ] **Step 1: Failing tests:** fixture with `tEXt` `Author\0Efe`, `iTXt` XMP, `zTXt` comment, `eXIf` (Task 2 blob), `tIME`, plus `iCCP` and `pHYs` (chunks built with `crc32fast` by `common::png_with`) → after clean: scan empty, no `Efe` in bytes, `iCCP` and `pHYs` byte-identical, pixels identical; `nothing_to_remove`; `bad_crc_is_error`.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement** with `img_parts::png::Png`: drop `eXIf tEXt iTXt zTXt tIME`; `tEXt`/`iTXt` keyword `Author`/`Copyright` → People, `Software` → Software, `Creation Time` → Time, rest → Other.
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(core): PNG scan and clean`

### Task 6: WebP

**Files:** Create `crates/privaclean-core/src/webp.rs`; Test `crates/privaclean-core/tests/webp.rs`

**Interfaces:** Produces `webp::scan`, `webp::clean`. Consumes `exif_fields`.

- [ ] **Step 1: Failing tests:** lossless 16×8 WebP from `image`, wrapped by `common::webp_extended(exif, xmp, icc)` into VP8X form → after clean: scan empty, `ICCP` kept, VP8X EXIF (bit 3) and XMP (bit 2) flags cleared and ICC flag (bit 5) still set, RIFF size field equals file length − 8, pixels identical; `nothing_to_remove`.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement** with `img_parts::webp::WebP`; fix the VP8X flag byte by hand if the crate does not.
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(core): WebP scan and clean`

### Task 7: PDF

**Files:** Create `crates/privaclean-core/src/pdf.rs`; Test `crates/privaclean-core/tests/pdf.rs`, fixture `tests/fixtures/incremental.pdf` (hand-written, see step 1)

**Interfaces:** Produces `pdf::scan`, `pdf::clean`.

- [ ] **Step 1: Failing tests:**
  - `info_and_xmp_removed`: a one-page PDF made with `lopdf` with Info `Author (Efe Serdar)`, `Creator (Word)`, `Producer (macOS Quartz)`, `CreationDate (D:20261112214310+03'00')` and a catalog `/Metadata` XMP stream → scan has People/`author`, Software/`creator`, Software/`producer`, Time/`created`, Other/`xmp`; after clean scan is empty and bytes contain no `Efe Serdar`; extracted page text equal before and after (`lopdf` `extract_text`).
  - `incremental_history_gone`: `incremental.pdf` = a revision with Author `Old Name`, then an appended update setting Author `New Name` → cleaned bytes contain neither name.
  - `embedded_image_warns`: a page with an XObject image → `warnings` contains `PdfEmbeddedImages`.
  - `encrypted_is_locked`: trailer with `/Encrypt` → `Err(Locked)`.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement** with `lopdf`: load, remove trailer `/Info`, remove catalog `/Metadata` and the object it points to, `prune_objects()`, `compress()`, save to a fresh buffer (full rewrite, drops old revisions).
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(core): PDF scan and clean`

### Task 8: Office (DOCX, XLSX, PPTX)

**Files:** Create `crates/privaclean-core/src/office.rs`; Test `crates/privaclean-core/tests/office.rs`

**Interfaces:** Produces `office::scan(bytes, Format)`, `office::clean(bytes, Format)`. Consumes `jpeg::clean`, `png::clean`, `webp::clean` for `*/media/*` entries and their `scan` for reporting.

- [ ] **Step 1: Failing tests** (zips built in-memory by `common::docx_with(parts)`):
  - `docprops_cleared`: `docProps/core.xml` with `dc:creator` `Efe`, `cp:lastModifiedBy` `Efe`, `dcterms:created`, `cp:revision` `14`; `docProps/app.xml` with `Company` `PrivaApps`, `TotalTime` `312`, `Template` `Normal.dotm`; `docProps/custom.xml` → scan lists People/`author`, People/`last_modified_by`, Time/`created`, Other/`revision`, People/`company`, Other/`editing_minutes`, Other/`template`, Other/`custom_properties`; after clean scan is empty, `custom.xml` and its relationship and `[Content_Types].xml` override are gone, and `word/document.xml` is byte-identical.
  - `media_exif_cleaned`: `word/media/image1.jpeg` carrying the Task 2 EXIF → scan has Location/`gps` (key prefixed `image1.jpeg: `), gone after clean.
  - `warnings`: `word/comments.xml` → `OfficeComments`; `<w:ins w:author=` in document.xml → `TrackedChanges`; xlsx `state="hidden"` sheet → `HiddenSheets`. Clean leaves these parts unchanged.
  - `zip_bomb`: an entry declaring 2 GiB uncompressed → `Err(TooLarge)` without allocating it.
  - `encrypted_office_is_locked`: a CFB (`D0 CF 11 E0`) file passed as Docx → `Err(Locked)`.
  - `opens_in_libreoffice` (marked `#[ignore]`, run manually): `soffice --headless --convert-to pdf` on the cleaned docx succeeds.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement** with `zip` + `quick-xml`: rewrite every entry in order; `core.xml` keeps its root and namespaces with personal elements removed; `app.xml` drops `Company`, `Manager`, `Template`, `TotalTime`, `HyperlinkBase`; `custom.xml` removed with its rel and override; media through the image cleaners; enforce the global size limits while reading.
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit** `feat(core): Office scan and clean`

### Task 9: File API, atomic write, rescan

**Files:** Modify `crates/privaclean-core/src/lib.rs`; Create `src/fsutil.rs` (port `AtomicFile` and `rename_no_clobber` from `~/Projeler/PrivaVault/crates/privavault-core/src/fsutil.rs`); Test `crates/privaclean-core/tests/api.rs`

**Interfaces:**
- Produces: `fn scan(path: &Path) -> Result<Report>` (`after: None`); `fn clean(path: &Path, dest: &Path, overwrite: bool) -> Result<Report>` (writes atomically, rescans `dest`, `after: Some(..)`); `fn default_dest(path: &Path) -> PathBuf` (`a/IMG.jpg` → `a/IMG.clean.jpg`, `a/rapor` → `a/rapor.clean`).
- Consumes: every format module's `scan`/`clean`, `detect`.

- [ ] **Step 1: Failing tests:** `scan_then_clean_jpeg` (Task 4 fixture on disk: before non-empty, after empty, original untouched byte-for-byte); `refuses_existing_dest` → `Err(Exists)`; `overwrite_in_place` (`dest == path`, `overwrite = true`) → file replaced, rescan empty; `unsupported_video` → `Err(Unsupported(Video))`, `unsupported_heic` likewise; `too_large` (sparse file of 513 MiB via `set_len`) → `Err(TooLarge)` without reading it; `turkish_path` (`Ağustos fotoğrafı.jpg` in a tempdir) works; `default_dest_names`.
- [ ] **Step 2: Run** — FAIL.
- [ ] **Step 3: Implement**; size check uses metadata before reading.
- [ ] **Step 4: Run** `cargo test -p privaclean-core` (all) — PASS. Also `cargo clippy -p privaclean-core -- -D warnings`.
- [ ] **Step 5: Commit** `feat(core): file API with atomic writes and rescan`

### Task 10: Fuzzing and CI

**Files:** Create `fuzz/Cargo.toml`, `fuzz/fuzz_targets/{jpeg,png,webp,pdf,office}.rs`, `.github/workflows/ci.yml` (fmt, clippy, test on ubuntu + windows), `.github/workflows/fuzz.yml` (weekly, 5 min per target; copy PrivaVault's)

**Interfaces:** Consumes the five `scan`/`clean` pairs.

- [ ] **Step 1:** Each target runs `scan(data)` and, when `Ok`, `clean(data)` and `scan(&cleaned)` and asserts the second scan has no fields.
- [ ] **Step 2: Run** each target 60 s locally (`RUSTC_BOOTSTRAP=1` recipe from PrivaVault's CLAUDE.md) — expect no crashes; fix any found with a regression test in the owning task's test file.
- [ ] **Step 3: Commit** `test(core): fuzz targets and CI`
