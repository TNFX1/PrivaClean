//! The file list and the per-file work behind the commands, kept free of Tauri so it is testable.

use crate::settings::Output;
use privaclean_core::{Error, Format};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Most files one drop or pick may add.
pub const LIMIT: usize = 10_000;

#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct Item {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Serialize, Default, PartialEq)]
pub struct Expanded {
    pub items: Vec<Item>,
    /// The walk stopped at `LIMIT`.
    pub truncated: bool,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct FieldView {
    pub category: &'static str,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
pub struct ScanView {
    pub format: &'static str,
    pub fields: Vec<FieldView>,
    pub warnings: Vec<&'static str>,
    /// Stable code for the UI's message: locked, too_large, unsupported, malformed, exists, io.
    pub error: Option<&'static str>,
}

#[derive(Debug, Serialize, Clone, PartialEq, Default)]
pub struct CleanView {
    pub dest: Option<PathBuf>,
    pub before: Vec<FieldView>,
    /// What a rescan of the written file still found. Empty means clean.
    pub after: Vec<FieldView>,
    pub error: Option<&'static str>,
}

/// Files under `paths` (folders walked recursively). Hidden entries and symlinks are skipped,
/// duplicates dropped, and the walk stops at `limit`.
pub fn expand(paths: &[PathBuf], limit: usize) -> Expanded {
    let mut out = Expanded::default();
    let mut seen = std::collections::HashSet::new();
    let mut stack: Vec<PathBuf> = paths.iter().rev().cloned().collect();
    while let Some(p) = stack.pop() {
        let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let Ok(rd) = std::fs::read_dir(&p) else { continue };
            let mut children: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|c| !is_hidden(c)).collect();
            children.sort();
            stack.extend(children.into_iter().rev());
        } else if meta.is_file() {
            let key = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if !seen.insert(key) {
                continue;
            }
            if out.items.len() == limit {
                out.truncated = true;
                break;
            }
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            out.items.push(Item { path: p, name, size: meta.len() });
        }
    }
    out
}

fn is_hidden(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

pub fn error_code(e: &Error) -> &'static str {
    match e {
        Error::Locked => "locked",
        Error::Signed => "signed",
        Error::TooLarge => "too_large",
        Error::Unsupported(_) => "unsupported",
        Error::Malformed(_) => "malformed",
        Error::Exists(_) => "exists",
        Error::Io(_) => "io",
    }
}

fn format_name(f: Format) -> &'static str {
    match f {
        Format::Jpeg => "jpeg",
        Format::Png => "png",
        Format::Webp => "webp",
        Format::Pdf => "pdf",
        Format::Docx => "docx",
        Format::Xlsx => "xlsx",
        Format::Pptx => "pptx",
        Format::Video => "video",
        Format::Heic => "heic",
        Format::Avif => "avif",
        Format::Webm => "webm",
        Format::Unknown => "unknown",
    }
}

fn views(s: &privaclean_core::Scan) -> Vec<FieldView> {
    use privaclean_core::Category::*;
    s.fields
        .iter()
        .map(|f| FieldView {
            category: match f.category {
                Location => "location",
                Device => "device",
                Time => "time",
                People => "people",
                Software => "software",
                Other => "other",
            },
            key: f.key.clone(),
            value: f.value.clone(),
        })
        .collect()
}

fn warning_names(s: &privaclean_core::Scan) -> Vec<&'static str> {
    use privaclean_core::Warning::*;
    s.warnings
        .iter()
        .map(|w| match w {
            OfficeComments => "comments",
            TrackedChanges => "tracked_changes",
            HiddenSheets => "hidden_sheets",
            PdfEmbeddedImages => "pdf_images",
            VideoGpsTrack => "video_gps_track",
        })
        .collect()
}

/// Where a cleaned copy goes, and whether it replaces an existing file.
pub fn dest_for(path: &Path, output: Output, folder: Option<&Path>) -> Result<(PathBuf, bool), &'static str> {
    match output {
        Output::Beside => Ok((privaclean_core::default_dest(path), false)),
        Output::Overwrite => Ok((path.to_path_buf(), true)),
        Output::Folder => {
            let dir = folder.ok_or("no_folder")?;
            Ok((dir.join(path.file_name().unwrap_or_default()), false))
        }
    }
}

pub fn scan_one(path: &Path) -> ScanView {
    match privaclean_core::scan(path) {
        Ok(r) => ScanView {
            format: format_name(r.format),
            fields: views(&r.before),
            warnings: warning_names(&r.before),
            error: None,
        },
        Err(e) => {
            // Only the head of the file: the error may be TooLarge, and detect() needs no more.
            let format = match &e {
                Error::Unsupported(f) => format_name(*f),
                _ => head(path).map(|b| format_name(privaclean_core::detect(&b))).unwrap_or("unknown"),
            };
            ScanView { format, error: Some(error_code(&e)), ..Default::default() }
        }
    }
}

pub fn clean_one(path: &Path, output: Output, folder: Option<&Path>) -> CleanView {
    let (dest, overwrite) = match dest_for(path, output, folder) {
        Ok(d) => d,
        Err(code) => return CleanView { error: Some(code), ..Default::default() },
    };
    match privaclean_core::clean(path, &dest, overwrite) {
        Ok(r) => CleanView {
            dest: Some(dest),
            before: views(&r.before),
            after: r.after.as_ref().map(views).unwrap_or_default(),
            error: None,
        },
        Err(e) => {
            // The message names the file in the way, not the original.
            let dest = if let Error::Exists(p) = &e { Some(p.clone()) } else { None };
            CleanView { dest, error: Some(error_code(&e)), ..Default::default() }
        }
    }
}

fn head(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut b = Vec::new();
    std::fs::File::open(path)?.take(64 * 1024).read_to_end(&mut b)?;
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn jpeg_with_gps() -> Vec<u8> {
        // smallest valid JPEG + an APP1 EXIF carrying Make = "TestCam"
        let exif: &[u8] = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x0f\0\x02\0\0\0\x08\0\0\0\x1a\0\0\0\0TestCam\0";
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE1];
        v.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(exif);
        v.extend_from_slice(include_bytes!("../tests/tiny.jpg").get(2..).unwrap());
        v
    }

    #[test]
    fn expand_walks_folders_skips_hidden_and_symlinks() {
        let d = tempfile::tempdir().unwrap();
        let sub = d.path().join("Tatil fotoğrafları");
        fs::create_dir_all(sub.join("iç")).unwrap();
        fs::write(sub.join("a.jpg"), b"x").unwrap();
        fs::write(sub.join("iç/b.pdf"), b"xy").unwrap();
        fs::write(sub.join(".gizli.jpg"), b"x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&sub, sub.join("loop")).unwrap();
        let e = expand(&[sub.clone(), d.path().join("missing.jpg")], LIMIT);
        let mut names: Vec<_> = e.items.iter().map(|i| i.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["a.jpg", "b.pdf"]);
        assert!(!e.truncated);
        assert_eq!(e.items.iter().find(|i| i.name == "b.pdf").unwrap().size, 2);
    }

    #[test]
    fn expand_stops_at_limit() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..5 {
            fs::write(d.path().join(format!("{i}.jpg")), b"x").unwrap();
        }
        let e = expand(&[d.path().to_path_buf()], 3);
        assert_eq!(e.items.len(), 3);
        assert!(e.truncated);
    }

    #[test]
    fn expand_dedupes() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.jpg");
        fs::write(&f, b"x").unwrap();
        assert_eq!(expand(&[f.clone(), f.clone(), d.path().to_path_buf()], LIMIT).items.len(), 1);
    }

    #[test]
    fn error_codes() {
        assert_eq!(error_code(&Error::Locked), "locked");
        assert_eq!(error_code(&Error::Signed), "signed");
        assert_eq!(error_code(&Error::TooLarge), "too_large");
        assert_eq!(error_code(&Error::Unsupported(Format::Video)), "unsupported");
        assert_eq!(error_code(&Error::Malformed("x".into())), "malformed");
        assert_eq!(error_code(&Error::Exists(PathBuf::from("a"))), "exists");
        assert_eq!(error_code(&Error::Io(std::io::Error::other("x"))), "io");
    }

    #[test]
    fn destinations() {
        let p = Path::new("/home/u/IMG.jpg");
        assert_eq!(dest_for(p, Output::Beside, None), Ok((PathBuf::from("/home/u/IMG.clean.jpg"), false)));
        assert_eq!(dest_for(p, Output::Overwrite, None), Ok((p.to_path_buf(), true)));
        assert_eq!(
            dest_for(p, Output::Folder, Some(Path::new("/tmp/out"))),
            Ok((PathBuf::from("/tmp/out/IMG.jpg"), false))
        );
        assert_eq!(dest_for(p, Output::Folder, None), Err("no_folder"));
    }

    #[test]
    fn scan_and_clean_one() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("IMG.jpg");
        fs::write(&f, jpeg_with_gps()).unwrap();
        let s = scan_one(&f);
        assert_eq!(s.format, "jpeg");
        assert!(s.fields.iter().any(|x| x.category == "device" && x.value == "TestCam"), "{s:?}");
        let c = clean_one(&f, Output::Beside, None);
        assert_eq!(c.error, None);
        assert!(!c.before.is_empty() && c.after.is_empty());
        assert_eq!(c.dest, Some(d.path().join("IMG.clean.jpg")));
        // second run: the copy exists, nothing is overwritten
        assert_eq!(clean_one(&f, Output::Beside, None).error, Some("exists"));
    }

    #[test]
    fn unsupported_and_missing_files_report_codes() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("notes.txt");
        fs::write(&t, b"hello").unwrap();
        assert_eq!(scan_one(&t).error, Some("unsupported"));
        assert_eq!(scan_one(&d.path().join("gone.jpg")).error, Some("io"));
        assert_eq!(clean_one(&d.path().join("gone.jpg"), Output::Beside, None).error, Some("io"));
    }

    #[test]
    fn exists_error_names_the_file_in_the_way() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("IMG.jpg");
        fs::write(&src, jpeg_with_gps()).unwrap();
        fs::write(d.path().join("IMG.clean.jpg"), b"old").unwrap();
        let v = clean_one(&src, Output::Beside, None);
        assert_eq!(v.error, Some("exists"));
        assert_eq!(v.dest.as_deref(), Some(d.path().join("IMG.clean.jpg").as_path()));
    }

    #[test]
    fn unsupported_scan_keeps_the_format_without_reading_the_file() {
        let d = tempfile::tempdir().unwrap();
        let v = d.path().join("clip.webm");
        fs::write(&v, [0x1A, 0x45, 0xDF, 0xA3, 0, 0, 0, 0]).unwrap();
        let s = scan_one(&v);
        assert_eq!(s.error, Some("unsupported"));
        assert_eq!(s.format, "webm");
    }
}
