mod common;
use common::contains;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use privaclean_core::{pdf, Category, Error, Warning};

const TEXT: &str = "Hello PrivaClean";

/// One page with a line of text; `info` goes in the trailer, optional XMP and image.
fn build(info: lopdf::Dictionary, xmp: bool, image: bool) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
    let mut resources = dictionary! { "Font" => dictionary! { "F1" => font_id } };
    if image {
        let img = Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 1, "Height" => 1, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 },
            vec![0x80],
        );
        let img_id = doc.add_object(img);
        resources.set("XObject", dictionary! { "Im1" => img_id });
    }
    let content = Content {
        operations: vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 24.into()]),
            Operation::new("Td", vec![72.into(), 720.into()]),
            Operation::new("Tj", vec![Object::string_literal(TEXT)]),
            Operation::new("ET", vec![]),
        ],
    };
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
    let page_id = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages_id, "Contents" => content_id, "Resources" => resources, "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()] });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1 }),
    );
    let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => pages_id };
    if xmp {
        let m = doc.add_object(Stream::new(
            dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
            common::xmp_packet("Efe Serdar")[29..].to_vec(),
        ));
        catalog.set("Metadata", m);
    }
    let catalog_id = doc.add_object(catalog);
    doc.trailer.set("Root", catalog_id);
    if !info.is_empty() {
        let info_id = doc.add_object(info);
        doc.trailer.set("Info", info_id);
    }
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn personal_info() -> lopdf::Dictionary {
    dictionary! {
        "Author" => Object::string_literal("Efe Serdar"),
        "Creator" => Object::string_literal("Word"),
        "Producer" => Object::string_literal("macOS Quartz"),
        "CreationDate" => Object::string_literal("D:20261112214310+03'00'"),
    }
}

fn page_text(pdf: &[u8]) -> String {
    Document::load_mem(pdf).unwrap().extract_text(&[1]).unwrap()
}

#[test]
fn info_and_xmp_removed() {
    let d = build(personal_info(), true, false);
    let f = pdf::scan(&d).unwrap().fields;
    for (cat, key, value) in [
        (Category::People, "author", "Efe Serdar"),
        (Category::Software, "creator", "Word"),
        (Category::Software, "producer", "macOS Quartz"),
        (Category::Time, "created", "2026-11-12 21:43"),
        (Category::Other, "xmp", "Efe Serdar"),
    ] {
        assert!(f.iter().any(|x| x.category == cat && x.key == key && x.value == value), "{key} in {f:?}");
    }
    let c = pdf::clean(&d).unwrap();
    assert_eq!(pdf::scan(&c).unwrap().fields, vec![]);
    assert!(!contains(&c, b"Efe Serdar") && !contains(&c, b"Quartz"));
    assert_eq!(page_text(&c), page_text(&d));
    assert!(page_text(&c).contains(TEXT));
}

/// A second revision appended as an incremental update: the old Author stays in the file's bytes.
fn incremental() -> Vec<u8> {
    let mut d = build(dictionary! { "Author" => Object::string_literal("Old Name") }, false, false);
    let text = String::from_utf8_lossy(&d).into_owned();
    let prev: usize = text.rsplit("startxref").next().unwrap().split_whitespace().next().unwrap().parse().unwrap();
    let doc = Document::load_mem(&d).unwrap();
    let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
    let new_id = doc.max_id + 1;
    let obj_at = d.len();
    d.extend_from_slice(format!("{new_id} 0 obj\n<< /Author (New Name) >>\nendobj\n").as_bytes());
    let xref_at = d.len();
    d.extend_from_slice(
        format!("xref\n0 1\n0000000000 65535 f \n{new_id} 1\n{obj_at:010} 00000 n \ntrailer\n<< /Size {} /Root {} {} R /Info {new_id} 0 R /Prev {prev} >>\nstartxref\n{xref_at}\n%%EOF\n", new_id + 1, root.0, root.1)
            .as_bytes(),
    );
    d
}

#[test]
fn incremental_history_gone() {
    let d = incremental();
    assert!(contains(&d, b"Old Name") && contains(&d, b"New Name"));
    assert!(pdf::scan(&d).unwrap().fields.iter().any(|f| f.value == "New Name"));
    let c = pdf::clean(&d).unwrap();
    assert!(!contains(&c, b"Old Name") && !contains(&c, b"New Name"));
}

#[test]
fn embedded_image_warns() {
    let d = build(dictionary! {}, false, true);
    assert!(pdf::scan(&d).unwrap().warnings.contains(&Warning::PdfEmbeddedImages));
}

#[test]
fn nothing_to_remove() {
    let d = build(dictionary! {}, false, false);
    assert_eq!(pdf::scan(&d).unwrap().fields, vec![]);
    assert_eq!(page_text(&pdf::clean(&d).unwrap()), page_text(&d));
}

#[test]
fn encrypted_is_locked() {
    let mut doc = Document::load_mem(&build(personal_info(), false, false)).unwrap();
    let enc = doc.add_object(dictionary! { "Filter" => "Standard", "V" => 1, "R" => 2, "O" => Object::string_literal(vec![0u8; 32]), "U" => Object::string_literal(vec![0u8; 32]), "P" => -4 });
    doc.trailer.set("Encrypt", enc);
    let mut d = Vec::new();
    doc.save_to(&mut d).unwrap();
    assert!(matches!(pdf::scan(&d), Err(Error::Locked)));
    assert!(matches!(pdf::clean(&d), Err(Error::Locked)));
}

#[test]
fn garbage_is_malformed() {
    assert!(matches!(pdf::scan(b"%PDF-1.7\nnot really"), Err(Error::Malformed(_))));
}

/// Writes the personal-info PDF used by tests/robustness.rs. Run with --ignored after changes.
#[test]
#[ignore = "writes files"]
fn write_sample_fixture() {
    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/sample.pdf"),
        build(personal_info(), true, true),
    )
    .unwrap();
}

#[test]
fn non_ascii_date_does_not_panic() {
    let d = build(
        dictionary! { "CreationDate" => Object::String(b"D:20261112214\x88310".to_vec(), lopdf::StringFormat::Literal) },
        false,
        false,
    );
    let f = pdf::scan(&d).unwrap().fields;
    assert!(f.iter().any(|x| x.key == "created"), "{f:?}");
}

#[test]
fn xmp_under_other_key_removed() {
    let mut doc = Document::load_mem(&build(dictionary! {}, false, false)).unwrap();
    let m = doc.add_object(Stream::new(
        dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
        common::xmp_packet("Efe Serdar")[29..].to_vec(),
    ));
    let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
    doc.get_dictionary_mut(root).unwrap().set("Odd", m);
    let mut d = Vec::new();
    doc.save_to(&mut d).unwrap();
    assert!(pdf::scan(&d).unwrap().fields.iter().any(|f| f.key == "xmp"));
    let c = pdf::clean(&d).unwrap();
    assert_eq!(pdf::scan(&c).unwrap().fields, vec![]);
}

/// Found by the pdf fuzzer: a plain dictionary (not a stream) typed Metadata.
#[test]
fn metadata_dictionary_removed() {
    let mut doc = Document::load_mem(&build(dictionary! {}, false, false)).unwrap();
    let m = doc.add_object(dictionary! { "Type" => "Metadata" });
    let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
    doc.get_dictionary_mut(root).unwrap().set("Odd", m);
    let mut d = Vec::new();
    doc.save_to(&mut d).unwrap();
    assert!(!pdf::scan(&d).unwrap().fields.is_empty());
    assert_eq!(pdf::scan(&pdf::clean(&d).unwrap()).unwrap().fields, vec![]);
}

/// Review finding: a compressed XMP stream must not be inflated without a limit.
#[test]
fn xmp_flate_bomb_bounded() {
    use std::io::Write;
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(&vec![b'A'; 64 << 20]).unwrap(); // 64 MiB of nothing, ~64 KiB compressed
    let mut doc = Document::load_mem(&build(dictionary! {}, false, false)).unwrap();
    let m = doc.add_object(Stream::new(
        dictionary! { "Type" => "Metadata", "Subtype" => "XML", "Filter" => "FlateDecode" },
        e.finish().unwrap(),
    ));
    let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
    doc.get_dictionary_mut(root).unwrap().set("Metadata", m);
    let mut d = Vec::new();
    doc.save_to(&mut d).unwrap();
    let f = pdf::scan(&d).unwrap().fields;
    assert!(f.iter().any(|x| x.key == "xmp" && x.value == "present"), "{f:?}");
}

fn with_catalog_entry(key: &str, value: Object) -> Vec<u8> {
    let mut doc = Document::load_mem(&build(personal_info(), false, false)).unwrap();
    let root = doc.trailer.get(b"Root").and_then(Object::as_reference).unwrap();
    doc.get_object_mut(root).and_then(Object::as_dict_mut).unwrap().set(key, value);
    let mut d = Vec::new();
    doc.save_to(&mut d).unwrap();
    d
}

#[test]
fn signed_pdf_is_left_alone() {
    // a signature field whose value is a direct /Sig dictionary, as many signing tools write it
    let sig = dictionary! { "Type" => "Sig", "Filter" => "Adobe.PPKLite", "ByteRange" => vec![0.into(), 10.into(), 20.into(), 30.into()], "Contents" => Object::string_literal(vec![0u8; 8]) };
    let field = dictionary! { "FT" => "Sig", "T" => Object::string_literal("Signature1"), "V" => sig };
    let d = with_catalog_entry("AcroForm", dictionary! { "Fields" => vec![Object::Dictionary(field)] }.into());
    assert!(!pdf::scan(&d).unwrap().fields.is_empty(), "scanning still shows what is inside");
    assert!(matches!(pdf::clean(&d), Err(Error::Signed)));
    // certified / usage-rights documents carry /Perms in the catalog
    let p = with_catalog_entry("Perms", dictionary! { "DocMDP" => dictionary! {} }.into());
    assert!(matches!(pdf::clean(&p), Err(Error::Signed)));
}
