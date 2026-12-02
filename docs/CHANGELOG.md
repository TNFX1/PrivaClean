# Changelog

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
