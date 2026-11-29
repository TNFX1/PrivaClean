mod common;
use common::*;
use privaclean_core::exif::orientation;
use privaclean_core::{jpeg, Error};

fn dirty() -> Vec<u8> {
    jpeg_with(&[
        (0xE1, app1(&phone_exif())),
        (0xE1, xmp_packet("Efe Serdar")),
        (0xED, b"Photoshop 3.0\08BIM\x04\x04\0\0\0\0\0\0".to_vec()),
        (0xFE, b"secret".to_vec()),
    ])
}

fn exif_of(jpg: &[u8]) -> Option<Vec<u8>> {
    let j = img_parts::jpeg::Jpeg::from_bytes(jpg.to_vec().into()).ok()?;
    j.segments()
        .iter()
        .find(|s| s.marker() == 0xE1 && s.contents().starts_with(b"Exif\0\0"))
        .map(|s| s.contents()[6..].to_vec())
}

#[test]
fn removes_everything_personal() {
    let d = dirty();
    let before = jpeg::scan(&d).unwrap();
    assert!(before.fields.iter().any(|f| f.key == "camera_model"));
    assert!(before.fields.iter().any(|f| f.key == "xmp" && f.value == "Efe Serdar"), "{:?}", before.fields);
    assert!(before.fields.iter().any(|f| f.key == "iptc"));
    assert!(before.fields.iter().any(|f| f.key == "comment" && f.value == "secret"));
    let c = jpeg::clean(&d).unwrap();
    assert_eq!(jpeg::scan(&c).unwrap().fields, vec![]);
    for needle in [&b"iPhone"[..], b"secret", b"xmpmeta", b"Efe", b"8BIM"] {
        assert!(!contains(&c, needle), "{} left", String::from_utf8_lossy(needle));
    }
}

#[test]
fn pixels_identical() {
    let d = dirty();
    assert_eq!(decode_rgb(&jpeg::clean(&d).unwrap()), decode_rgb(&d));
}

#[test]
fn orientation_kept() {
    let c = jpeg::clean(&dirty()).unwrap();
    assert_eq!(orientation(&exif_of(&c).expect("one-tag EXIF written")), Some(6));
}

#[test]
fn upright_photo_gets_no_exif() {
    let d = jpeg_with(&[(0xE1, app1(&exif_blob("A", "B", "2026:01:01 00:00:00", None, 1)))]);
    assert_eq!(exif_of(&jpeg::clean(&d).unwrap()), None);
}

#[test]
fn icc_kept() {
    let d = jpeg_with(&[(0xE2, icc_segment()), (0xE1, app1(&phone_exif()))]);
    assert!(contains(&jpeg::clean(&d).unwrap(), &icc_segment()));
}

#[test]
fn mpf_and_trailer_removed() {
    let mut second =
        jpeg_with(&[(0xE1, app1(&exif_blob("Apple", "DepthCam", "2026:01:01 00:00:00", Some((41.0, 29.0)), 1)))]);
    let mut d = jpeg_with(&[(0xE2, b"MPF\0MM\0\x2a\0\0\0\x08".to_vec())]);
    d.append(&mut second);
    assert!(jpeg::scan(&d).unwrap().fields.iter().any(|f| f.key == "extra_images"));
    let c = jpeg::clean(&d).unwrap();
    assert!(!contains(&c, b"DepthCam") && !contains(&c, b"MPF\0"));
    assert_eq!(&c[c.len() - 2..], &[0xFF, 0xD9]);
    assert_eq!(c.windows(2).filter(|w| w == &[0xFF, 0xD8]).count(), 1, "only one SOI left");
}

#[test]
fn nothing_to_remove() {
    let p = plain_jpeg();
    assert_eq!(jpeg::scan(&p).unwrap().fields, vec![]);
    assert_eq!(decode_rgb(&jpeg::clean(&p).unwrap()), decode_rgb(&p));
}

#[test]
fn truncated_is_error() {
    assert!(matches!(jpeg::clean(&dirty()[..20]), Err(Error::Malformed(_))));
    assert!(matches!(jpeg::scan(&dirty()[..20]), Err(Error::Malformed(_))));
}

#[test]
fn adobe_app14_kept() {
    let adobe = b"Adobe\0\x64\0\0\0\0\x02".to_vec();
    let d = jpeg_with(&[(0xEE, adobe.clone()), (0xE1, app1(&phone_exif()))]);
    assert!(contains(&jpeg::clean(&d).unwrap(), &adobe));
    assert!(!jpeg::scan(&d).unwrap().fields.iter().any(|f| f.key == "app14"));
}

/// Review finding: broken EXIF must not block cleaning.
#[test]
fn broken_exif_still_cleaned() {
    let d = jpeg_with(&[(0xE1, app1(&broken_exif()))]);
    assert!(jpeg::scan(&d).unwrap().fields.iter().any(|f| f.key == "exif"));
    let c = jpeg::clean(&d).unwrap();
    assert_eq!(jpeg::scan(&c).unwrap().fields, vec![]);
}

// Found by the weekly fuzz run (2026-11-29): an invalid marker before the image made the cleaned file
// end in two EOIs, so the re-check reported an "extra image" the clean had already removed.
#[test]
fn cleaned_fuzz_case_rescans_clean() {
    let bytes = include_bytes!("fixtures/fuzz/jpeg-extra-after-clean.jpg");
    let cleaned = jpeg::clean(bytes).expect("cleans");
    let s = jpeg::scan(&cleaned).expect("rescans");
    assert!(s.fields.is_empty(), "left after clean: {:?}", s.fields);
}
