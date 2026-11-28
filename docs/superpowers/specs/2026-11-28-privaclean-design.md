# PrivaClean: design

Date: 2026-11-28. Status: draft for approval.

## Intent

Photos and documents carry hidden data that people share without knowing: a phone photo's GPS
position (often the sender's home), the device and its serial number, the time it was taken; a
Word or PDF file's author, company and editing history. PrivaClean shows that data in plain words
and removes it before the file is shared, entirely on the user's computer.

It is the third PrivaApps product, beside PrivaBlock (trackers) and PrivaVault (encryption), and
replaces the user's earlier private NW.js app PrivaEXIF (TNFX1/PrivaEXIF, left private, not reused).
The hook for marketing is concrete and visual: "this photo knows where you live."

## Goals (1.0)

1. Show what a file reveals, grouped the way a person thinks about it: Location, Device, Time,
   People (author, company, last editor), Software, Other.
2. Remove it, producing a file that looks and opens exactly as before.
3. Prove it: after cleaning, rescan the output and show what is left (ideally nothing).
4. Work on many files at once (drop a folder), and from the file manager's right-click menu.
5. Run on Linux and Windows, offline, in English and Turkish.

## Non-goals (1.0)

- Video (MP4/MOV) and HEIC/HEIF. Both are ISO-BMFF containers; one box parser will serve both in
  1.1. In 1.0 these files are listed as "not supported yet", never silently skipped.
- Editing: resize, rotate, convert, compress (PrivaEXIF had these; they are a different product).
- Anything that changes visible content: blurring faces or plates, removing comments or tracked
  changes from a document's body.
- macOS, mobile, a browser version.

## Anti-goals (a failure even if it works)

- Saying "clean" while something identifying is left. Unsupported parts are named, not hidden.
- Changing how the file looks: a cleaned photo that shows rotated, has shifted colours, or lost
  quality through re-encoding.
- Touching the original without the user asking. The default writes a copy.
- Any network traffic about the user's files. (The app's opt-in update check, as in PrivaVault, is
  the only network call.)

## What gets cleaned

| Format | Removed | Kept, on purpose | Method |
| --- | --- | --- | --- |
| JPEG | EXIF (APP1), XMP (APP1), IPTC/Photoshop (APP13), comments (COM), maker notes, thumbnails | ICC colour profile; Orientation, rewritten as a minimal EXIF with that one tag | segment surgery, no re-encode |
| PNG | `eXIf`, `tEXt`, `iTXt`, `zTXt`, `tIME` chunks | `iCCP`/`sRGB`/`gAMA`/`cHRM`, `pHYs` | chunk surgery |
| WebP | `EXIF`, `XMP ` chunks; VP8X flags fixed | `ICCP` | RIFF chunk surgery |
| PDF | Info dictionary (Author, Creator, Producer, Title, Subject, Keywords, dates), XMP metadata stream, older revisions from incremental saves | page content | full rewrite (not an incremental save, which would keep the old data) |
| DOCX/XLSX/PPTX | `docProps/core.xml` (creator, last modified by, dates, revision), `docProps/app.xml` (company, manager, template, total editing time), `docProps/custom.xml`; EXIF in embedded images (`*/media/*`) via the image cleaners | document body | zip rewrite |

Reported but not changed in 1.0 (shown as a warning on that file): comments and tracked changes in
Office files with their authors' names; images embedded inside PDFs; hidden sheets.

## How a person uses it

```
┌ PrivaClean ─────────────────────────────────────────────┐
│  Drop photos, PDFs or Office files here, or [Choose]     │
├──────────────────────────────┬──────────────────────────┤
│ ● IMG_2041.jpg   📍 3 risks  │ IMG_2041.jpg             │
│ ● report.docx    👤 2 risks  │ Location  41.01, 28.97   │
│ ✓ logo.png       nothing     │           near Istanbul  │
│ ! clip.mp4       not yet     │ Device    iPhone 15 Pro  │
│                              │ Taken     12 Nov, 21:43  │
│                              │ Software  iOS 18.1       │
├──────────────────────────────┴──────────────────────────┤
│ [Clean 2 files]   Save as: copies next to originals  ▾  │
└─────────────────────────────────────────────────────────┘
```

1. Drop files or a folder (recursive), or right-click in Nautilus/Explorer: "Remove hidden info"
   opens the window with those files loaded.
2. Each file gets a badge: how many risky fields, or "nothing found", or "not supported yet".
3. Selecting a file shows its fields in plain words. GPS shows coordinates and the nearest town,
   from a bundled offline place list (GeoNames cities15000, about 2 MB), never an online map.
4. "Clean" writes copies (`IMG_2041.clean.jpg` beside the original) or, if chosen in the menu,
   into a folder, or over the originals after a confirmation.
5. Every output is rescanned; the badge turns to "clean" only when the rescan finds nothing
   removable. Anything left is listed.

Terminal: `privaclean scan <files>` and `privaclean clean [--in-place] <files>` (Unix, like
PrivaVault's CLI).

## Constraints

- Same stack and conventions as PrivaVault: Rust workspace (`crates/privaclean-core` +
  `src-tauri`), Tauri 2, static `ui/` with strict CSP and no `innerHTML`, English + Turkish i18n,
  output paths chosen on the Rust side, atomic writes (port PrivaVault's `AtomicFile`).
- Packaging like PrivaVault: AppImage, .deb, Arch PKGBUILD + AUR, Flatpak, Windows NSIS installer,
  Nautilus extension, updater with signed manifests.
- Look: PrivaVault's UI tokens; logo `~/Projeler/PrivaApps-logo/privaclean/privaclean-logo.svg`
  (teal tile, happy hedgehog with sparkles).
- MIT, public repo TNFX1/PrivaClean, created when the first build runs.
- GeoNames data is CC BY 4.0: credit it in the About dialog and README.
- Password-protected PDFs and Office files are reported as "locked, can't clean", not opened.
- Parsers read untrusted files: no panics on malformed input, size limits, cargo-fuzz targets per
  format, as PrivaVault does.

## Approaches considered

1. **Tauri + Rust, on PrivaVault's skeleton (chosen).** Lossless, byte-level edits per format; small
   native binary; reuses packaging, updater, CI and UI tokens. Cost: one cleaner per format.
2. **A "clean on upload" feature inside PrivaBlock.** Cheap, but only covers files uploaded through
   the browser, and an extension cannot rewrite local files. Kept as a possible later add-on.
3. **Re-encode everything through ffmpeg / ImageMagick.** One code path for all formats, but loses
   quality, changes colours and file sizes, and adds a large bundled dependency. Rejected by the
   anti-goal on visible change.

## Proving it works

- A fixture corpus with known metadata per format (phone JPEGs with GPS and maker notes, PNG with
  text chunks, WebP with EXIF, a PDF saved incrementally, Office files with authors and EXIF'd
  embedded images).
- For each: after cleaning, the scanner finds no removable fields, and the decoded pixels (images)
  or page text (PDF) or document body (Office) are identical to the original's.
- Orientation test: a rotated phone photo still displays upright after cleaning.
- Fuzz targets per parser; malformed files give an error on that file, never a crash.

## Left to the builder

Crate choices (for example `img-parts` for JPEG/PNG/WebP segments, `lopdf`, `zip` + `quick-xml`),
module layout, exact wording of field labels, file naming details, the Explorer context-menu
mechanism on Windows.

## Calls made without asking (check these)

- HEIC moves to 1.1 with video, because both need the same container parser.
- Default output is a copy next to the original (`.clean` suffix); overwriting needs a confirmation.
- Orientation and colour profiles are kept, so cleaned photos look identical.
- Nearest-town lookup ships offline with the app (about 2 MB).
- Comments and tracked changes in Office files are reported, not removed, in 1.0.
