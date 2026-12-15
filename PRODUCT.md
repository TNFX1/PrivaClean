# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Tauri 2 desktop app (Rust backend, static HTML/CSS/JS frontend with a strict CSP and no `innerHTML`), same skeleton as PrivaVault. Linux and Windows.

## Users

Non-technical people about to share a photo or document: posting a phone photo online, sending a PDF or Word file by mail or chat. They do not know what EXIF or XMP is and should never need to.

## Product Purpose

Show, in plain words, what a file reveals about the person who made it (where a photo was taken, which phone, when, who wrote a document, which company), and remove it before sharing, offline. Success: the file is shared without that data, looks exactly the same, and the user understood what was in it.

## Positioning

Lossless, offline cleaning with proof: images are not re-encoded, and every cleaned file is rescanned so "clean" is only shown when nothing removable is left. Anything that could not be cleaned is named, never hidden.

## Operating Context

Opened right before sharing: a few files are dropped on the window (or sent from the file manager's right-click menu), checked, cleaned, and the window is closed. Short, one-off sessions. Folders work, but a large archive clean-up is a secondary case.

## Capabilities and Constraints

- Formats: JPEG, PNG, WebP, PDF, DOCX, XLSX, PPTX (1.0); HEIC/HEIF/AVIF and MP4/MOV/3GP (1.1, blanked in place, no size limit). WebM/MKV are listed as "not supported yet".
- Categories shown: Location (coordinates + nearest town), Device, Time, People, Software, Other.
- Default output: a copy beside the original named `name.clean.ext`; overwriting the original needs a confirmation.
- Reported but not changed: Office comments, tracked changes and hidden sheets; images inside PDFs. Password-protected files are reported as locked.
- No network access except PrivaVault-style opt-in update checks. No account, no telemetry.
- English and Turkish.
- Core library: `crates/privaclean-core` (`scan`, `clean`, `default_dest`).

## Brand Commitments

- Third app of the PrivaApps family (PrivaBlock, PrivaVault). Owner (2026-11-29): the UI must NOT copy PrivaVault; a new, modern look that may later be brought to PrivaVault too.
- Logo: `~/Projeler/PrivaApps-logo/privaclean/privaclean-logo.svg` (teal tile, happy hedgehog with sparkles), chosen by the owner.
- Voice: plain, direct, no jargon; say what a field means for the person ("shows where you live"), not the tag name.

## Evidence on Hand

No users, testimonials or metrics yet. Do not invent any.

## Product Principles

1. Plain words first; technical detail only on request.
2. Never claim clean unless the rescan proves it; name what stays.
3. The original file is untouched unless the user says otherwise.
4. Fast in and out: drop, see, clean, done.
