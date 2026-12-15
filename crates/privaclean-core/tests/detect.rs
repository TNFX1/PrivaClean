use privaclean_core::{detect, Format};
use std::io::Write;

fn zip_with_types(content_types: &str) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut buf);
    z.start_file("[Content_Types].xml", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(content_types.as_bytes()).unwrap();
    z.finish().unwrap();
    buf.into_inner()
}

fn ftyp(brand: &[u8; 4]) -> Vec<u8> {
    let mut v = vec![0, 0, 0, 24];
    v.extend_from_slice(b"ftyp");
    v.extend_from_slice(brand);
    v.extend_from_slice(&[0; 12]);
    v
}

#[test]
fn detect_by_magic() {
    assert_eq!(detect(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]), Format::Jpeg);
    assert_eq!(detect(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0]), Format::Png);
    assert_eq!(detect(b"RIFF\x10\0\0\0WEBPVP8L"), Format::Webp);
    assert_eq!(detect(b"%PDF-1.7\n"), Format::Pdf);
    assert_eq!(detect(&ftyp(b"heic")), Format::Heic);
    assert_eq!(detect(&ftyp(b"heix")), Format::Heic);
    assert_eq!(detect(&ftyp(b"mif1")), Format::Heic);
    assert_eq!(detect(&ftyp(b"isom")), Format::Video);
    assert_eq!(detect(&ftyp(b"mp42")), Format::Video);
    assert_eq!(detect(&ftyp(b"qt  ")), Format::Video);
    assert_eq!(detect(&[0x1A, 0x45, 0xDF, 0xA3, 0]), Format::Webm);
    assert_eq!(detect(&ftyp(b"avif")), Format::Avif);
    assert_eq!(detect(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1]), Format::Unknown);
    assert_eq!(detect(&[]), Format::Unknown);
}

#[test]
fn detect_office_by_content_types() {
    let ct = |s: &str| {
        format!(
            r#"<Types><Override ContentType="application/vnd.openxmlformats-officedocument.{s}.main+xml"/></Types>"#
        )
    };
    assert_eq!(detect(&zip_with_types(&ct("wordprocessingml.document"))), Format::Docx);
    assert_eq!(detect(&zip_with_types(&ct("spreadsheetml.sheet"))), Format::Xlsx);
    assert_eq!(detect(&zip_with_types(&ct("presentationml.presentation"))), Format::Pptx);
    assert_eq!(detect(&zip_with_types("<Types/>")), Format::Unknown);
}

#[test]
fn support_flags() {
    assert!(Format::Jpeg.is_supported());
    assert!(Format::Docx.is_supported());
    assert!(Format::Video.is_supported());
    assert!(Format::Heic.is_supported());
    assert!(!Format::Webm.is_supported());
    assert!(!Format::Unknown.is_supported());
}
