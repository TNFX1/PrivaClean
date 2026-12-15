use crate::model::Format;
use std::io::{Cursor, Read};

const TYPES_LIMIT: u64 = 1 << 20;

pub fn detect(b: &[u8]) -> Format {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Format::Jpeg
    } else if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Format::Png
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Format::Webp
    } else if b.starts_with(b"%PDF-") {
        Format::Pdf
    } else if b.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        Format::Webm
    } else if b.len() >= 12 && &b[4..8] == b"ftyp" {
        match &b[8..12] {
            b"avif" | b"avis" => Format::Avif,
            b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"mif2" => Format::Heic,
            _ => Format::Video,
        }
    } else if b.starts_with(b"PK\x03\x04") {
        office_kind(b)
    } else {
        Format::Unknown
    }
}

fn office_kind(b: &[u8]) -> Format {
    let Ok(mut z) = zip::ZipArchive::new(Cursor::new(b)) else { return Format::Unknown };
    let Ok(f) = z.by_name("[Content_Types].xml") else { return Format::Unknown };
    let mut s = String::new();
    if f.take(TYPES_LIMIT).read_to_string(&mut s).is_err() {
        return Format::Unknown;
    }
    if s.contains("wordprocessingml") {
        Format::Docx
    } else if s.contains("spreadsheetml") {
        Format::Xlsx
    } else if s.contains("presentationml") {
        Format::Pptx
    } else {
        Format::Unknown
    }
}
