mod common;
use common::*;
use privaclean_core::{office, Category, Error, Format, Warning};

fn props() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("docProps/core.xml", CORE_XML.into()),
        ("docProps/app.xml", APP_XML.into()),
        ("docProps/custom.xml", CUSTOM_XML.into()),
    ]
}

#[test]
fn docprops_cleared() {
    let d = docx_with(&props());
    let f = office::scan(&d, Format::Docx).unwrap().fields;
    for (cat, key, value) in [
        (Category::People, "author", "Efe"),
        (Category::People, "last_modified_by", "Efe"),
        (Category::Time, "created", "2026-11-12 21:43"),
        (Category::Other, "revision", "14"),
        (Category::People, "company", "PrivaApps"),
        (Category::Other, "editing_minutes", "312"),
        (Category::Other, "template", "Normal.dotm"),
        (Category::Other, "custom_properties", "1"),
    ] {
        assert!(f.iter().any(|x| x.category == cat && x.key == key && x.value == value), "{key} in {f:?}");
    }
    let c = office::clean(&d, Format::Docx).unwrap();
    assert_eq!(office::scan(&c, Format::Docx).unwrap().fields, vec![]);
    assert_eq!(zip_entry(&c, "docProps/custom.xml"), None);
    let ct = String::from_utf8(zip_entry(&c, "[Content_Types].xml").unwrap()).unwrap();
    let rels = String::from_utf8(zip_entry(&c, "_rels/.rels").unwrap()).unwrap();
    assert!(!ct.contains("custom.xml") && !rels.contains("custom.xml"), "{ct}\n{rels}");
    assert!(ct.contains("/docProps/core.xml") && rels.contains("docProps/app.xml"), "other parts stay registered");
    assert_eq!(zip_entry(&c, "word/document.xml").unwrap(), DOCUMENT_XML.as_bytes());
    let core = String::from_utf8(zip_entry(&c, "docProps/core.xml").unwrap()).unwrap();
    assert!(core.contains("coreProperties") && !core.contains("Efe"), "{core}");
    let app = String::from_utf8(zip_entry(&c, "docProps/app.xml").unwrap()).unwrap();
    assert!(!app.contains("PrivaApps") && !app.contains("Normal.dotm") && !app.contains("312"), "{app}");
}

#[test]
fn media_exif_cleaned() {
    let img = jpeg_with(&[(0xE1, app1(&phone_exif()))]);
    let d = docx_with(&[("word/media/image1.jpeg", img)]);
    let f = office::scan(&d, Format::Docx).unwrap().fields;
    assert!(f.iter().any(|x| x.category == Category::Location && x.key == "image1.jpeg: gps"), "{f:?}");
    let c = office::clean(&d, Format::Docx).unwrap();
    assert_eq!(office::scan(&c, Format::Docx).unwrap().fields, vec![]);
    assert!(!contains(&zip_entry(&c, "word/media/image1.jpeg").unwrap(), b"iPhone"));
}

#[test]
fn warnings_reported_content_untouched() {
    let doc_with_ins =
        DOCUMENT_XML.replace("<w:r>", r#"<w:ins w:id="1" w:author="Efe"><w:r>"#).replace("</w:r>", "</w:r></w:ins>");
    let d = office_zip(
        DOCX_TYPE,
        &[("word/document.xml", doc_with_ins.clone().into()), ("word/comments.xml", b"<w:comments/>".to_vec())],
    );
    let s = office::scan(&d, Format::Docx).unwrap();
    assert!(s.warnings.contains(&Warning::OfficeComments) && s.warnings.contains(&Warning::TrackedChanges), "{s:?}");
    let c = office::clean(&d, Format::Docx).unwrap();
    assert_eq!(zip_entry(&c, "word/document.xml").unwrap(), doc_with_ins.as_bytes());

    let x = office_zip(
        XLSX_TYPE,
        &[(
            "xl/workbook.xml",
            br#"<workbook><sheets><sheet name="a" sheetId="1" state="hidden"/></sheets></workbook>"#.to_vec(),
        )],
    );
    assert!(office::scan(&x, Format::Xlsx).unwrap().warnings.contains(&Warning::HiddenSheets));
}

#[test]
fn nothing_to_remove() {
    let d = docx_with(&[]);
    assert_eq!(office::scan(&d, Format::Docx).unwrap().fields, vec![]);
    let c = office::clean(&d, Format::Docx).unwrap();
    assert_eq!(zip_entry(&c, "word/document.xml").unwrap(), DOCUMENT_XML.as_bytes());
}

/// Patch the declared uncompressed size of every entry to 2 GiB.
fn declare_huge(mut z: Vec<u8>) -> Vec<u8> {
    let huge = 0x8000_0000u32.to_le_bytes();
    let mut i = 0;
    while i + 4 <= z.len() {
        match &z[i..i + 4] {
            [0x50, 0x4b, 0x03, 0x04] => z[i + 22..i + 26].copy_from_slice(&huge),
            [0x50, 0x4b, 0x01, 0x02] => z[i + 24..i + 28].copy_from_slice(&huge),
            _ => {}
        }
        i += 1;
    }
    z
}

#[test]
fn zip_bomb() {
    let d = declare_huge(docx_with(&props()));
    assert!(matches!(office::scan(&d, Format::Docx), Err(Error::TooLarge)));
    assert!(matches!(office::clean(&d, Format::Docx), Err(Error::TooLarge)));
}

#[test]
fn encrypted_office_is_locked() {
    let mut cfb = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    cfb.resize(512, 0);
    assert!(matches!(office::scan(&cfb, Format::Docx), Err(Error::Locked)));
    assert!(matches!(office::clean(&cfb, Format::Docx), Err(Error::Locked)));
}

#[test]
#[ignore = "needs LibreOffice; run with --ignored"]
fn opens_in_libreoffice() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("t.docx");
    std::fs::write(&p, office::clean(&docx_with(&props()), Format::Docx).unwrap()).unwrap();
    let ok = std::process::Command::new("soffice")
        .args(["--headless", "--convert-to", "pdf", "--outdir"])
        .arg(dir.path())
        .arg(&p)
        .status()
        .unwrap();
    assert!(ok.success() && dir.path().join("t.pdf").exists());
}

#[test]
fn non_ascii_date_does_not_panic() {
    let core = CORE_XML.replace("2026-11-12T21:43:10Z", "2026-11-12T21:4ş:10Z");
    let d = docx_with(&[("docProps/core.xml", core.into())]);
    assert!(office::scan(&d, Format::Docx).unwrap().fields.iter().any(|f| f.key == "created"));
}

const PPTX_TYPE: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";

/// Review finding: pptx comments live in ppt/comments/comment1.xml, authors in commentAuthors.xml.
#[test]
fn pptx_comments_warn() {
    let d = office_zip(
        PPTX_TYPE,
        &[
            ("ppt/presentation.xml", b"<p:presentation/>".to_vec()),
            ("ppt/comments/comment1.xml", b"<p:cmLst/>".to_vec()),
            ("ppt/commentAuthors.xml", br#"<p:cmAuthorLst><p:cmAuthor name="Efe"/></p:cmAuthorLst>"#.to_vec()),
        ],
    );
    assert!(office::scan(&d, Format::Pptx).unwrap().warnings.contains(&Warning::OfficeComments));
}

/// Review finding: Excel writes the save folder (with the Windows user name) into workbook.xml.
#[test]
fn xlsx_abs_path_removed() {
    let wb = r#"<workbook xmlns:mc="m" xmlns:x15ac="x"><mc:AlternateContent><mc:Choice Requires="x15"><x15ac:absPath url="C:\Users\efe\Belgeler\" xmlns:x15ac="x"/></mc:Choice></mc:AlternateContent><sheets><sheet name="a" sheetId="1"/></sheets></workbook>"#;
    let d = office_zip(XLSX_TYPE, &[("xl/workbook.xml", wb.into())]);
    let f = office::scan(&d, Format::Xlsx).unwrap().fields;
    assert!(
        f.iter().any(|x| x.category == Category::People && x.key == "file_path" && x.value.contains(r"C:\Users\efe")),
        "{f:?}"
    );
    let c = office::clean(&d, Format::Xlsx).unwrap();
    assert_eq!(office::scan(&c, Format::Xlsx).unwrap().fields, vec![]);
    let wb2 = String::from_utf8(zip_entry(&c, "xl/workbook.xml").unwrap()).unwrap();
    assert!(!wb2.contains("Users") && wb2.contains(r#"<sheet name="a""#), "{wb2}");
}
