# PrivaClean App Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The PrivaClean desktop app around `privaclean-core`: drop or right-click files, see what they reveal in plain words, clean them, done. Linux and Windows.

**Architecture:** Tauri 2 crate `src-tauri/` (package `privaclean`, lib `privaclean_lib`) on PrivaVault's skeleton: `platform.rs` and `settings.rs` ported, a thin command layer in `lib.rs`, a Unix CLI in `cli.rs` run from `main.rs` before the window. Static `ui/` (HTML, CSS, JS, strict CSP, no `innerHTML`, English + Turkish). Work runs on blocking threads; results stream to the UI as events.

**Tech Stack:** Tauri 2, tauri-plugin-dialog / opener / single-instance / updater, serde, the PrivaVault UI tokens (IBM Plex Sans), Node's built-in test runner for UI logic.

**Spec:** `docs/superpowers/specs/2026-11-28-privaclean-design.md`; product record `PRODUCT.md`.

## Global Constraints

- Identifier `com.privaclean.app`, product name `PrivaClean`, version from the workspace (`0.1.0`).
- No network access except the opt-in update check (off by default, hidden in Flatpak), as in PrivaVault.
- Output paths are decided on the Rust side: `default_dest()` beside the original, a folder picked in a native dialog opened from Rust, or the original itself after the UI's confirmation. The UI never sends an output path.
- Plain language first: field keys from the core are translated to sentences ("Where the photo was taken"); raw keys only in a "Details" disclosure.
- Never show "clean" unless the core's `after` scan is empty; otherwise list what stayed.
- Look (owner chose 2026-11-29, impeccable direction round, seed:56d22fd1c66fe651): **Metro Hattı / transit wayfinding**. Sketch to match: `docs/ui-direction-metro.html`. Dark ink rail (#111418) with logo, nav and a category legend; white work area; right panel #f7f8f9. Signage grotesk (Archivo, wide 110–118% for display; self-host the woff2, no CDN at runtime). Category line colours: Nerede #e4002b, Cihaz #0072ce, Ne zaman #ffb81c, Kim #00a651, Uygulamalar #8e4aae, Diğer #8a8f98; brand/primary teal #0f8f84. Signature move: the selected file's findings drawn as a vertical metro line, one station per finding, station size = sensitivity (location biggest); after cleaning the line dims, removed stations go hollow grey, and a 'TEMİZ' proof mark appears only when the rescan is empty (else the stations that stayed stay lit). Before/after shown on the same line. File rows carry coloured dots per category + a pill badge. Pill buttons. **Owner (2026-11-29): both a dark and a light theme, switchable** — Settings: Sistem / Açık / Koyu (already in `settings.rs` + i18n), plus a one-click light/dark toggle in the rail; dark theme designed as its own palette (deep ink ground, line colours lifted for contrast), not an inverted light theme. Not PrivaVault's look.
- No Claude/AI attribution in commits or PRs. No Flathub submission.

## Review Focus

1. A dropped folder with thousands of files, or a symlink loop — expect a bounded walk (10 000 files, no symlink following) and a notice, no hang.
2. Files that vanish or become unreadable between scan and clean — expect a per-file error, the rest continue.
3. Mixed batches (supported, unsupported, locked, already clean) — expect each row to say which, and the Clean button to count only cleanable files.
4. Overwrite mode — expect one explicit confirmation per batch and the original's permissions kept (core does this).
5. Very long or non-UTF-8 file names in the list and in Nautilus arguments — expect no crash and readable text.

---

### Task 1: App crate, settings and platform

**Files:** Create `src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json,src/main.rs,src/lib.rs,src/settings.rs,src/platform.rs}`, `src-tauri/icons/*` (from `~/Projeler/PrivaApps-logo/privaclean/privaclean-logo.svg` via `cargo tauri icon`), workspace member added.

**Interfaces:** Produces `settings::Settings { theme: Theme, language: String, output: Output, check_updates: bool, onboarding_done: bool }`, `enum Output { Beside, Folder, Overwrite }`, `Settings::load(dir) / save(dir)`; `platform::{config_dir, launch_paths, prefers_dark}` as in PrivaVault.

- [ ] Port PrivaVault's settings tests (defaults private, roundtrip + 0600, corrupt file moved aside, unknown fields) with the new fields; default `output = Beside`, `check_updates = false`. Port platform tests (`config_dir` names `privaclean`). Run `cargo test -p privaclean` — RED, then implement — GREEN.
- [ ] `cargo build -p privaclean` succeeds with an empty `ui/index.html`. Commit `feat(app): Tauri crate, settings, platform`.

### Task 2: File list and commands

**Files:** Create `src-tauri/src/files.rs`; Modify `src-tauri/src/lib.rs`; Test inline `#[cfg(test)]` in `files.rs`.

**Interfaces:**
- `files::expand(paths: &[PathBuf], limit: usize) -> Expanded { items: Vec<Item>, truncated: bool }`; `Item { path, name, size, format: Format }`; recursive, skips hidden entries and symlinks, stops at `limit` (10 000).
- Commands: `add_paths(paths) -> Expanded`, `pick_inputs(folders: bool) -> Expanded` (dialog), `scan_file(path) -> ScanView`, `clean_files(paths) -> ()` emitting `clean-progress { index, path, result: CleanView }` per file and `clean-done { cleaned, failed }`, `pick_output_folder() -> Option<PathBuf>` (stored in state, never accepted from the UI), `reveal(path)`, `get_settings`, `save_settings`, `take_launch_paths`, `app_info`, `cancel`.
- `ScanView { format, supported, fields: Vec<FieldView{category,key,value}>, warnings, error: Option<String code> }`; `CleanView { dest, before, after, error }`. Error codes: `locked`, `too_large`, `unsupported`, `malformed`, `exists`, `io`.

- [ ] Tests: `expand` on a tempdir with nested folders, a hidden file, a symlink loop and `limit = 3` (truncated); error code mapping for each `privaclean_core::Error`; `Folder` mode with no folder picked → `clean_files` refuses with `no_folder`. RED → GREEN.
- [ ] Commit `feat(app): file list and commands`.

### Task 3: Terminal commands

**Files:** Create `src-tauri/src/cli.rs` (Unix), wire in `main.rs`.

- [ ] `privaclean scan <files…>` prints each file's fields as `Category  key  value`; `privaclean clean [--in-place] <files…>` writes `.clean` copies (or in place) and prints what stayed; exit code 0 all clean, 1 some failed, 2 usage. Tests call `cli::run(args) -> (code, stdout)` on temp files from the core's fixtures. RED → GREEN. Commit `feat(app): scan and clean from the terminal`.

### Task 4: The window

**Files:** Create `ui/index.html`, `ui/css/app.css`, `ui/js/{app.js,i18n.js,labels.js,util.js}`, `ui/fonts/*` (copy PrivaVault's Plex files + OFL), `tests/ui/ui.test.js`.

**Interfaces:** `labels.js` exports `label(key, lang) -> { title, hint }` for every field key the core can emit (including the `<image>: <key>` prefix form) and `group(category, lang)`; `i18n.js` holds every UI string in `en` and `tr`.

- [ ] UI tests (Node): every `data-i18n` id in `index.html` exists in both languages; every core field key listed in `tests/ui/keys.txt` (generated from core sources) has a label in both; an unknown key falls back to a readable title. RED → GREEN.
- [ ] Build the screen with impeccable (craft floor, detector, finish reviewer) on PrivaVault 2.5.x's current layout (reference: `~/Claude/privavault-kilitle-sonra.png`, `~/Claude/privavault-klasor-agaci.png`; source `~/Projeler/PrivaVault/ui/`): rail (logo, "Check files", This session, offline note, Settings, version); main = page title + one-line intro; left column = drop card with the scan ring + Add files / Add folder, file list card below it (name, size, badge, ×, Clear); right column = selected file's findings grouped in plain categories, "Save cleaned files" select (next to originals / in a folder… / replace originals), full-width primary "Clean N files" button. Empty, scanning, clean, partly clean, locked, unsupported and error states. Light and dark. Turkish strings fit.
- [ ] Commit `feat(ui): PrivaClean window`.

### Task 5: Right-click menus and file associations

**Files:** `packaging/linux/nautilus/privaclean.py`, `packaging/linux/com.privaclean.app.desktop`, `com.privaclean.app.metainfo.xml`, `packaging/windows/hooks.nsh`.

- [ ] Nautilus item "Remove hidden info" / "Gizli bilgileri temizle" on supported files and folders, launching `privaclean <paths>`; desktop file `MimeType=image/jpeg;image/png;image/webp;application/pdf;` + OOXML types; Windows Explorer verb via NSIS registry for the same extensions. Python unit test for the menu's file filter. Commit `feat(packaging): context menus`.

### Task 6: Packaging and release CI

**Files:** `.github/workflows/release.yml`, `packaging/arch/PKGBUILD`, `packaging/aur/privaclean/PKGBUILD`, `packaging/flatpak/*`, `tools/release/*` (adapted from PrivaVault).

- [ ] Tag `v*` builds deb, rpm, AppImage, Arch package, Windows setup + portable, `latest.json`; updater public key in `tauri.conf.json`. **Owner step:** generate the updater signing key (`cargo tauri signer generate`) and add the secrets to the repo; the plan stops here for it. Commit `ci: release builds`.

### Task 7: README and screenshots

- [ ] README (what it removes, what it keeps, what it can't do yet, GeoNames credit, screenshots light/dark taken through the inspector, never full-screen). Commit `docs: README`.
