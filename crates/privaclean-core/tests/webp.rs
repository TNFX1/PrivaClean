mod common;
use common::*;
use privaclean_core::webp;

const ICC: &[u8] = b"fake-icc-profile-bytes";

#[test]
fn removes_exif_and_xmp_keeps_icc() {
    let d = webp_extended(Some(&phone_exif()), Some(&xmp_packet("Efe Serdar")[29..]), Some(ICC));
    let f = webp::scan(&d).unwrap().fields;
    assert!(
        f.iter().any(|x| x.key == "camera_model") && f.iter().any(|x| x.key == "xmp" && x.value == "Efe Serdar"),
        "{f:?}"
    );
    let c = webp::clean(&d).unwrap();
    assert_eq!(webp::scan(&c).unwrap().fields, vec![]);
    assert!(!contains(&c, b"iPhone") && !contains(&c, b"Efe"));
    assert!(contains(&c, ICC));
    let flags = c[20];
    assert_eq!(flags & 0x08, 0, "EXIF flag cleared");
    assert_eq!(flags & 0x04, 0, "XMP flag cleared");
    assert_ne!(flags & 0x20, 0, "ICC flag kept");
    assert_eq!(u32::from_le_bytes(c[4..8].try_into().unwrap()) as usize, c.len() - 8, "RIFF size");
    assert_eq!(decode_rgb(&c), decode_rgb(&d));
}

#[test]
fn nothing_to_remove() {
    let p = plain_webp();
    assert_eq!(webp::scan(&p).unwrap().fields, vec![]);
    assert_eq!(decode_rgb(&webp::clean(&p).unwrap()), decode_rgb(&p));
}

#[test]
fn broken_exif_still_cleaned() {
    let d = webp_extended(Some(&broken_exif()), None, None);
    assert!(webp::scan(&d).unwrap().fields.iter().any(|f| f.key == "exif"));
    assert_eq!(webp::scan(&webp::clean(&d).unwrap()).unwrap().fields, vec![]);
}

#[test]
fn c2pa_removed() {
    let mut d = webp_extended(None, None, None);
    d.extend_from_slice(b"C2PA\x10\0\0\0c2pa-manifestEfe");
    let riff = (d.len() - 8) as u32;
    d[4..8].copy_from_slice(&riff.to_le_bytes());
    assert!(webp::scan(&d).unwrap().fields.iter().any(|f| f.key == "c2pa"));
    let c = webp::clean(&d).unwrap();
    assert!(!contains(&c, b"c2pa-manifest"));
    assert_eq!(decode_rgb(&c), decode_rgb(&d));
}
