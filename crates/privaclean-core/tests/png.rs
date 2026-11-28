mod common;
use common::*;
use privaclean_core::{png, Category, Error};

fn kept() -> Vec<Vec<u8>> {
    vec![
        png_chunk(b"iCCP", b"prof\0\0\x78\x9c\x03\0\0\0\0\x01"),
        png_chunk(b"pHYs", &[0, 0, 0x0b, 0x13, 0, 0, 0x0b, 0x13, 1]),
    ]
}

fn dirty() -> Vec<u8> {
    let mut c = kept();
    c.push(png_chunk(b"tEXt", b"Author\0Efe"));
    c.push(png_chunk(b"tEXt", b"Software\0GIMP 3.0"));
    let mut itxt = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
    itxt.extend_from_slice(&xmp_packet("Efe Serdar")[29..]);
    c.push(png_chunk(b"iTXt", &itxt));
    c.push(png_chunk(b"zTXt", b"Comment\0\0\x78\x9c\x2b\x4e\x4d\x2e\x4a\x2d\x01\x00\x08\xd1\x02\x87"));
    c.push(png_chunk(b"eXIf", &phone_exif()));
    c.push(png_chunk(b"tIME", &[0x07, 0xEA, 11, 12, 21, 43, 10]));
    png_with(&c)
}

#[test]
fn removes_text_exif_time() {
    let d = dirty();
    let f = png::scan(&d).unwrap().fields;
    for (cat, key) in [
        (Category::People, "author"),
        (Category::Software, "software"),
        (Category::People, "xmp"),
        (Category::Other, "comment"),
        (Category::Device, "camera_model"),
        (Category::Time, "modified"),
    ] {
        assert!(f.iter().any(|x| x.category == cat && x.key == key), "{key} missing in {f:?}");
    }
    assert!(f.iter().any(|x| x.key == "comment" && x.value == "secret"), "{f:?}");
    let c = png::clean(&d).unwrap();
    assert_eq!(png::scan(&c).unwrap().fields, vec![]);
    assert!(!contains(&c, b"Efe") && !contains(&c, b"iPhone") && !contains(&c, b"tIME"));
    for k in kept() {
        assert!(contains(&c, &k), "colour/physical chunk must survive");
    }
    assert_eq!(decode_rgb(&c), decode_rgb(&d));
}

#[test]
fn nothing_to_remove() {
    let p = plain_png();
    assert_eq!(png::scan(&p).unwrap().fields, vec![]);
    assert_eq!(decode_rgb(&png::clean(&p).unwrap()), decode_rgb(&p));
}

#[test]
fn bad_crc_is_error() {
    let mut d = dirty();
    let i = d.windows(4).position(|w| w == b"tEXt").unwrap();
    d[i + 5] ^= 0xFF; // flip a data byte, CRC no longer matches
    assert!(matches!(png::scan(&d), Err(Error::Malformed(_))));
    assert!(matches!(png::clean(&d), Err(Error::Malformed(_))));
}

#[test]
fn broken_exif_still_cleaned() {
    let d = png_with(&[png_chunk(b"eXIf", &broken_exif())]);
    assert!(png::scan(&d).unwrap().fields.iter().any(|f| f.key == "exif"));
    assert_eq!(png::scan(&png::clean(&d).unwrap()).unwrap().fields, vec![]);
}

/// Review finding: C2PA Content Credentials (`caBX`) carry creator and edit history.
#[test]
fn c2pa_removed() {
    let d = png_with(&[png_chunk(b"caBX", b"c2pa-manifest-Efe")]);
    assert!(png::scan(&d).unwrap().fields.iter().any(|f| f.key == "c2pa"));
    let c = png::clean(&d).unwrap();
    assert_eq!(png::scan(&c).unwrap().fields, vec![]);
    assert!(!contains(&c, b"c2pa-manifest"));
}
