//! PNG: drop text, EXIF and time chunks; keep colour and physical-size chunks.

use crate::exif::exif_fields_lenient;
use crate::model::{Category, Error, Field, Result, Scan};
use img_parts::png::Png;
use img_parts::Bytes;
use std::io::Read;

// caBX: C2PA Content Credentials (creator, edit history)
const DROP: [&[u8; 4]; 6] = [b"eXIf", b"tEXt", b"iTXt", b"zTXt", b"tIME", b"caBX"];
const TEXT_LIMIT: u64 = 1 << 20;

fn parse(bytes: &[u8]) -> Result<Png> {
    // img-parts verifies every chunk's CRC
    Png::from_bytes(Bytes::copy_from_slice(bytes)).map_err(|e| Error::Malformed(format!("PNG: {e}")))
}

fn text_field(keyword: &str, value: String) -> Field {
    let (cat, key) = match keyword {
        "Author" => (Category::People, "author".to_string()),
        "Copyright" => (Category::People, "copyright".to_string()),
        "Software" => (Category::Software, "software".to_string()),
        "Creation Time" => (Category::Time, "created".to_string()),
        "XML:com.adobe.xmp" => return Field::new(Category::People, "xmp", crate::xmp::summary(&value)),
        k => (Category::Other, k.to_lowercase().replace(' ', "_")),
    };
    Field::new(cat, key, value)
}

fn inflate(data: &[u8]) -> String {
    let mut s = String::new();
    match flate2::read::ZlibDecoder::new(data).take(TEXT_LIMIT).read_to_string(&mut s) {
        Ok(_) => s,
        Err(_) => "present".into(),
    }
}

pub fn scan(bytes: &[u8]) -> Result<Scan> {
    let p = parse(bytes)?;
    let mut s = Scan::default();
    for c in p.chunks() {
        let d = c.contents();
        let mut parts = d.splitn(2, |&b| b == 0);
        let keyword = String::from_utf8_lossy(parts.next().unwrap_or_default()).to_string();
        let rest = parts.next().unwrap_or_default();
        match &c.kind() {
            b"eXIf" => s.fields.extend(exif_fields_lenient(d)),
            b"caBX" => s.fields.push(Field::new(Category::Other, "c2pa", "present")),
            b"tEXt" => s.fields.push(text_field(&keyword, String::from_utf8_lossy(rest).into())),
            // zTXt: method byte, then zlib data
            b"zTXt" => s.fields.push(text_field(&keyword, inflate(rest.get(1..).unwrap_or_default()))),
            // iTXt: flag, method, language\0, translated keyword\0, text
            b"iTXt" => {
                let compressed = rest.first() == Some(&1);
                let text = rest.get(2..).unwrap_or_default().splitn(3, |&b| b == 0).nth(2).unwrap_or_default();
                let value = if compressed { inflate(text) } else { String::from_utf8_lossy(text).into() };
                s.fields.push(text_field(&keyword, value));
            }
            b"tIME" if d.len() == 7 => s.fields.push(Field::new(
                Category::Time,
                "modified",
                format!("{:04}-{:02}-{:02} {:02}:{:02}", u16::from_be_bytes([d[0], d[1]]), d[2], d[3], d[4], d[5]),
            )),
            _ => {}
        }
    }
    Ok(s)
}

pub fn clean(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut p = parse(bytes)?;
    p.chunks_mut().retain(|c| !DROP.contains(&&c.kind()));
    Ok(p.encoder().bytes().to_vec())
}
