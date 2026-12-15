mod common;
use common::*;
use privaclean_core::{clean, default_dest, scan, Error, Format};
use std::path::{Path, PathBuf};

fn dirty_jpeg() -> Vec<u8> {
    jpeg_with(&[(0xE1, app1(&phone_exif()))])
}

#[test]
fn scan_then_clean_jpeg() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("IMG_2041.jpg");
    std::fs::write(&src, dirty_jpeg()).unwrap();
    let r = scan(&src).unwrap();
    assert_eq!(r.format, Format::Jpeg);
    assert!(!r.before.fields.is_empty() && r.after.is_none());
    let dest = default_dest(&src);
    let r = clean(&src, &dest, false).unwrap();
    assert!(!r.before.fields.is_empty());
    assert_eq!(r.after.unwrap().fields, vec![]);
    assert_eq!(std::fs::read(&src).unwrap(), dirty_jpeg(), "original untouched");
    assert!(!contains(&std::fs::read(&dest).unwrap(), b"iPhone"));
    let leftovers: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(leftovers.len(), 2, "no temp files left: {leftovers:?}");
}

#[test]
fn refuses_existing_dest() {
    let dir = tempfile::tempdir().unwrap();
    let (src, dest) = (dir.path().join("a.jpg"), dir.path().join("a.clean.jpg"));
    std::fs::write(&src, dirty_jpeg()).unwrap();
    std::fs::write(&dest, b"keep me").unwrap();
    assert!(matches!(clean(&src, &dest, false), Err(Error::Exists(p)) if p == dest));
    assert_eq!(std::fs::read(&dest).unwrap(), b"keep me");
    assert!(matches!(clean(&src, &src, false), Err(Error::Exists(_))), "dest == source without overwrite");
}

#[test]
fn overwrite_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("a.jpg");
    std::fs::write(&src, dirty_jpeg()).unwrap();
    let r = clean(&src, &src, true).unwrap();
    assert_eq!(r.after.unwrap().fields, vec![]);
    assert_eq!(scan(&src).unwrap().before.fields, vec![]);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

fn ftyp_file(dir: &Path, name: &str, brand: &[u8; 4]) -> PathBuf {
    let mut v = vec![0, 0, 0, 24];
    v.extend_from_slice(b"ftyp");
    v.extend_from_slice(brand);
    v.extend_from_slice(&[0; 12]);
    let p = dir.join(name);
    std::fs::write(&p, v).unwrap();
    p
}

#[test]
fn webm_unsupported_iso_media_supported() {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path().join("clip.webm");
    std::fs::write(&w, [0x1A, 0x45, 0xDF, 0xA3, 0, 0, 0, 0]).unwrap();
    assert!(matches!(scan(&w), Err(Error::Unsupported(Format::Webm))));
    let v = ftyp_file(dir.path(), "clip.mp4", b"isom");
    let h = ftyp_file(dir.path(), "IMG.HEIC", b"heic");
    assert_eq!(scan(&v).unwrap().format, Format::Video);
    assert_eq!(clean(&h, &default_dest(&h), false).unwrap().after.unwrap().fields, vec![]);
}

#[test]
fn too_large() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("huge.jpg");
    let f = std::fs::File::create(&p).unwrap();
    f.set_len(513 << 20).unwrap(); // sparse: no real disk use
    assert!(matches!(scan(&p), Err(Error::TooLarge)));
    assert!(matches!(clean(&p, &default_dest(&p), false), Err(Error::TooLarge)));
}

#[test]
fn turkish_path() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("Belgeler");
    std::fs::create_dir(&sub).unwrap();
    let src = sub.join("Ağustos fotoğrafı.jpg");
    std::fs::write(&src, dirty_jpeg()).unwrap();
    let dest = default_dest(&src);
    assert_eq!(dest, sub.join("Ağustos fotoğrafı.clean.jpg"));
    assert_eq!(clean(&src, &dest, false).unwrap().after.unwrap().fields, vec![]);
}

#[test]
fn default_dest_names() {
    assert_eq!(default_dest(Path::new("a/IMG.jpg")), PathBuf::from("a/IMG.clean.jpg"));
    assert_eq!(default_dest(Path::new("a/rapor")), PathBuf::from("a/rapor.clean"));
    assert_eq!(default_dest(Path::new("x.tar.pdf")), PathBuf::from("x.tar.clean.pdf"));
}

/// Review finding: cleaning in place must not widen a private file's permissions.
#[cfg(unix)]
#[test]
fn overwrite_keeps_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("a.jpg");
    std::fs::write(&src, dirty_jpeg()).unwrap();
    std::fs::set_permissions(&src, std::fs::Permissions::from_mode(0o600)).unwrap();
    clean(&src, &src, true).unwrap();
    assert_eq!(std::fs::metadata(&src).unwrap().permissions().mode() & 0o777, 0o600);
}
