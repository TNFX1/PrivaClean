//! PrivaClean core: find and remove hidden metadata in photos and documents, offline.

pub mod bmff;
mod detect;
pub mod exif;
mod fsutil;
pub mod geo;
pub mod jpeg;
mod model;
pub mod office;
pub mod pdf;
pub mod png;
pub mod webp;
mod xmp;

pub use detect::detect;
pub use model::{Category, Error, Field, Format, Report, Result, Scan, Warning};

use std::path::{Path, PathBuf};

/// Larger inputs are refused before reading.
pub const SIZE_LIMIT: u64 = 512 << 20;

fn read_checked(path: &Path) -> Result<(Format, Vec<u8>)> {
    if std::fs::metadata(path)?.len() > SIZE_LIMIT {
        return Err(Error::TooLarge);
    }
    let bytes = std::fs::read(path)?;
    let format = detect(&bytes);
    if !format.is_supported() {
        return Err(Error::Unsupported(format));
    }
    Ok((format, bytes))
}

fn scan_bytes(format: Format, b: &[u8]) -> Result<Scan> {
    match format {
        Format::Jpeg => jpeg::scan(b),
        Format::Png => png::scan(b),
        Format::Webp => webp::scan(b),
        Format::Pdf => pdf::scan(b),
        Format::Docx | Format::Xlsx | Format::Pptx => office::scan(b, format),
        other => Err(Error::Unsupported(other)),
    }
}

fn clean_bytes(format: Format, b: &[u8]) -> Result<Vec<u8>> {
    match format {
        Format::Jpeg => jpeg::clean(b),
        Format::Png => png::clean(b),
        Format::Webp => webp::clean(b),
        Format::Pdf => pdf::clean(b),
        Format::Docx | Format::Xlsx | Format::Pptx => office::clean(b, format),
        other => Err(Error::Unsupported(other)),
    }
}

/// Photos and videos in ISO media boxes are patched in place from disk, never loaded whole,
/// so they have no size limit. Detected from the first bytes; `None` for every other format.
fn media_format(path: &Path) -> Result<Option<Format>> {
    let mut head = [0u8; 16];
    let mut f = std::fs::File::open(path)?;
    let n = std::io::Read::read(&mut f, &mut head)?;
    Ok(Some(detect(&head[..n])).filter(|f| matches!(f, Format::Heic | Format::Avif | Format::Video)))
}

fn media_plan(path: &Path) -> Result<bmff::Plan> {
    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    bmff::plan(&mut f, len)
}

/// What a file reveals. `after` is `None`.
pub fn scan(path: &Path) -> Result<Report> {
    if let Some(format) = media_format(path)? {
        return Ok(Report { format, before: media_plan(path)?.scan, after: None });
    }
    let (format, bytes) = read_checked(path)?;
    Ok(Report { format, before: scan_bytes(format, &bytes)?, after: None })
}

/// Writes a cleaned copy to `dest` (atomically), then rescans what was written.
/// An existing `dest` (including `dest == path`) is replaced only when `overwrite` is set.
pub fn clean(path: &Path, dest: &Path, overwrite: bool) -> Result<Report> {
    if let Some(format) = media_format(path)? {
        return clean_media(format, path, dest, overwrite);
    }
    let (format, bytes) = read_checked(path)?;
    if !overwrite && std::fs::symlink_metadata(dest).is_ok() {
        return Err(Error::Exists(dest.to_path_buf()));
    }
    let before = scan_bytes(format, &bytes)?;
    let cleaned = clean_bytes(format, &bytes)?;
    let mut out = fsutil::AtomicFile::create(dest)?;
    out.write_all(&cleaned)?;
    out.commit(dest, overwrite)?;
    let after = scan_bytes(format, &std::fs::read(dest)?)?;
    Ok(Report { format, before, after: Some(after) })
}

fn clean_media(format: Format, path: &Path, dest: &Path, overwrite: bool) -> Result<Report> {
    use std::io::{Seek, SeekFrom, Write};
    if !overwrite && std::fs::symlink_metadata(dest).is_ok() {
        return Err(Error::Exists(dest.to_path_buf()));
    }
    let plan = media_plan(path)?;
    let mut out = fsutil::AtomicFile::create(dest)?;
    let f = out.file();
    std::io::copy(&mut std::fs::File::open(path)?, f)?;
    for p in &plan.patches {
        f.seek(SeekFrom::Start(p.at))?;
        f.write_all(&p.bytes)?;
    }
    f.sync_all()?;
    out.commit(dest, overwrite)?;
    let after = media_plan(dest)?.scan;
    Ok(Report { format, before: plan.scan, after: Some(after) })
}

/// `a/IMG.jpg` → `a/IMG.clean.jpg`; `a/rapor` → `a/rapor.clean`.
pub fn default_dest(path: &Path) -> PathBuf {
    // OsString, so names that are not valid UTF-8 survive unchanged
    let mut name = path.file_stem().unwrap_or_default().to_os_string();
    name.push(".clean");
    if let Some(ext) = path.extension() {
        name.push(".");
        name.push(ext);
    }
    path.with_file_name(name)
}
