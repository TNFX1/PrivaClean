# Changelog

## 1.1.2 — 2026-12-19

- After "A cleaned copy already exists", choosing another place to save (a folder, or over the originals)
  makes those files ready to clean again; before, the list had to be emptied and the files added again.
- Long names in "This session" end in "…" instead of scrolling the card sideways.

## 1.1.1 — 2026-12-16

- **Signed PDFs are left alone.** Cleaning rewrites the file, which breaks a digital signature (e-Devlet
  documents, signed contracts). PrivaClean still shows what such a PDF holds, but no longer cleans it.
- The app, its menus and its store texts now say it handles videos too.

## 1.1.0 — 2026-12-15

- **iPhone photos and videos**: HEIC, HEIF and AVIF photos and MP4, MOV and 3GP videos. PrivaClean shows and
  removes where they were taken, the phone's make and model, the app, the dates, titles, comments and XMP.
  Only the hidden data is overwritten in place, so the picture and sound are untouched and a video of any
  size works without being re-encoded.
- A video with a GPS track recorded inside the video itself (action and 360 cameras) gets a warning:
  that track stays.
- Right-click menus (Files, Dolphin, Windows Explorer) also offer these files.

## 1.0.2 — 2026-12-02

- **Try again** button on a file that couldn't be checked or cleaned (password-protected, a file in the way, no permission): fix the cause, press it, and the file is checked again and can be cleaned. No more removing and re-adding it.
- Camera settings (flash, exposure, white balance, metering, ISO, focal length…) now have plain names, and in Turkish their values are Turkish too.

## 1.0.1 — 2026-12-02

- Altitude reads "12.5 m" instead of an English sentence; "present" reads "Var" in Turkish.
- The Windows installer speaks Turkish, so the right-click menu is Turkish on Turkish Windows.

## 1.0.0 — 2026-11-29

First release: see and remove hidden data in JPEG, PNG, WebP, PDF, Word, Excel and PowerPoint files, offline. Right-click menus in GNOME Files, Dolphin and Explorer; `privaclean scan|clean` in the terminal.

- The window has the same look as PrivaVault (IBM Plex, light and dark), with PrivaClean's teal and one colour per kind of finding.
- A JPEG with a stray end-of-image marker no longer keeps an extra-image leftover after cleaning (found by fuzzing).
