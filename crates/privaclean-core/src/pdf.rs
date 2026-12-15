//! PDF: drop the Info dictionary and XMP metadata, then write the whole file fresh, which also
//! drops older revisions an incremental save left behind.

use crate::model::{Category, Error, Field, Result, Scan, Warning};
use lopdf::{Dictionary, Document, Object};

/// Enough for any real XMP packet; larger (or undecodable) streams are just reported as present.
const XMP_LIMIT: usize = 1 << 20;

fn load(bytes: &[u8]) -> Result<Document> {
    let doc = match Document::load_mem(bytes) {
        Ok(d) => d,
        Err(_) if bytes.windows(8).any(|w| w == b"/Encrypt") => return Err(Error::Locked),
        Err(e) => return Err(Error::Malformed(format!("PDF: {e}"))),
    };
    // saving would silently drop the protection, so even owner-password-only files are left alone
    if doc.was_encrypted() || doc.is_encrypted() {
        return Err(Error::Locked);
    }
    Ok(doc)
}

/// PDF text string: UTF-16BE with a BOM, else treat as Latin-1 (close to PDFDocEncoding).
fn text(o: &Object) -> String {
    let Object::String(b, _) = o else { return String::new() };
    if b.starts_with(&[0xFE, 0xFF]) {
        let u: Vec<u16> = b[2..].as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
        String::from_utf16_lossy(&u)
    } else {
        b.iter().map(|&c| c as char).collect()
    }
}

/// "D:20261112214310+03'00'" → "2026-11-12 21:43"
fn pdf_date(s: &str) -> String {
    let d = s.trim_start_matches("D:");
    if d.as_bytes().get(..12).is_some_and(|b| b.iter().all(u8::is_ascii_digit)) {
        format!("{}-{}-{} {}:{}", &d[0..4], &d[4..6], &d[6..8], &d[8..10], &d[10..12])
    } else {
        s.to_string()
    }
}

fn info_dict(doc: &Document) -> Option<&Dictionary> {
    match doc.trailer.get(b"Info").ok()? {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        Object::Dictionary(d) => Some(d),
        _ => None,
    }
}

pub fn scan(bytes: &[u8]) -> Result<Scan> {
    let doc = load(bytes)?;
    let mut s = Scan::default();
    if let Some(info) = info_dict(&doc) {
        for (k, v) in info.iter() {
            let value = text(v);
            if value.trim().is_empty() {
                continue;
            }
            let k = String::from_utf8_lossy(k);
            let (cat, key, value) = match k.as_ref() {
                "Author" => (Category::People, "author".to_string(), value),
                "Creator" => (Category::Software, "creator".to_string(), value),
                "Producer" => (Category::Software, "producer".to_string(), value),
                "CreationDate" => (Category::Time, "created".to_string(), pdf_date(&value)),
                "ModDate" => (Category::Time, "modified".to_string(), pdf_date(&value)),
                other => (Category::Other, other.to_lowercase(), value),
            };
            s.fields.push(Field::new(cat, key, value));
        }
    }
    let mut image = false;
    for obj in doc.objects.values() {
        let dict = match obj {
            Object::Stream(st) => &st.dict,
            Object::Dictionary(d) => d,
            _ => continue,
        };
        if dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"Image") {
            image = true;
        }
        if dict.get(b"Type").and_then(Object::as_name).is_ok_and(|n| n == b"Metadata") {
            let xml = match obj {
                Object::Stream(st) => st
                    .decompressed_content_with_limit(XMP_LIMIT)
                    .map(|x| String::from_utf8_lossy(&x).into_owned())
                    .unwrap_or_default(),
                _ => String::new(),
            };
            s.fields.push(Field::new(Category::Other, "xmp", crate::xmp::summary(&xml)));
        }
        if dict.has(b"PieceInfo") {
            s.fields.push(Field::new(Category::Software, "app_data", "present"));
        }
    }
    if image {
        s.warnings.push(Warning::PdfEmbeddedImages);
    }
    Ok(s)
}

/// A signature value (`/ByteRange`) or signature permissions (`/Perms`, DocMDP or usage rights).
/// Any rewrite of the file breaks them, so a signed PDF is never cleaned.
fn has_signature(o: &Object, depth: u8) -> bool {
    let dict = match o {
        Object::Stream(st) => &st.dict,
        Object::Dictionary(d) => d,
        Object::Array(a) => return depth > 0 && a.iter().any(|x| has_signature(x, depth - 1)),
        _ => return false,
    };
    dict.has(b"ByteRange") || dict.has(b"Perms") || (depth > 0 && dict.iter().any(|(_, v)| has_signature(v, depth - 1)))
}

pub fn is_signed(doc: &Document) -> bool {
    doc.objects.values().any(|o| has_signature(o, 4))
}

pub fn clean(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut doc = load(bytes)?;
    if is_signed(&doc) {
        return Err(Error::Signed);
    }
    doc.trailer.remove(b"Info");
    // XMP can hang off the catalog, pages or images; PieceInfo is per-application private data
    for obj in doc.objects.values_mut() {
        let dict = match obj {
            Object::Stream(st) => &mut st.dict,
            Object::Dictionary(d) => d,
            _ => continue,
        };
        dict.remove(b"Metadata");
        dict.remove(b"PieceInfo");
    }
    // metadata objects reachable some other way (odd keys, damaged files) go too
    let streams: Vec<_> = doc
        .objects
        .iter()
        .filter(|(_, o)| {
            let dict = match o {
                Object::Stream(st) => &st.dict,
                Object::Dictionary(d) => d,
                _ => return false,
            };
            dict.get(b"Type").and_then(Object::as_name).is_ok_and(|n| n == b"Metadata")
        })
        .map(|(id, _)| *id)
        .collect();
    for id in streams {
        doc.objects.remove(&id);
    }
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|e| Error::Malformed(format!("PDF: {e}")))?;
    Ok(out)
}
