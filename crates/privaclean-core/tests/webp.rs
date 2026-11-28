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
