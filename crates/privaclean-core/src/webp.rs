//! WebP: drop the EXIF and XMP chunks; img-parts then rewrites the VP8X flags and RIFF size.

use crate::exif::exif_fields_lenient;
use crate::model::{Category, Error, Field, Result, Scan};
use img_parts::riff::{RiffChunk, RiffContent};
use img_parts::webp::{WebP, CHUNK_EXIF, CHUNK_VP8X, CHUNK_XMP};
use img_parts::{Bytes, ImageEXIF};

/// C2PA Content Credentials (creator, edit history).
const C2PA: [u8; 4] = *b"C2PA";

fn parse(bytes: &[u8]) -> Result<WebP> {
    WebP::from_bytes(Bytes::copy_from_slice(bytes)).map_err(|e| Error::Malformed(format!("WebP: {e}")))
}

pub fn scan(bytes: &[u8]) -> Result<Scan> {
    let w = parse(bytes)?;
    let mut s = Scan::default();
    if let Some(e) = w.exif() {
        s.fields.extend(exif_fields_lenient(&e));
    } else if w.has_chunk(CHUNK_EXIF) {
        s.fields.push(Field::new(Category::Other, "exif", "present"));
    }
    for x in w.chunks_by_id(CHUNK_XMP) {
        let xml = x.content().data().map(|d| String::from_utf8_lossy(d).into_owned()).unwrap_or_default();
        s.fields.push(Field::new(Category::People, "xmp", crate::xmp::summary(&xml)));
    }
    if w.has_chunk(C2PA) {
        s.fields.push(Field::new(Category::Other, "c2pa", "present"));
    }
    Ok(s)
}

pub fn clean(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut w = parse(bytes)?;
    w.remove_chunks_by_id(CHUNK_XMP);
    w.remove_chunks_by_id(C2PA);
    w.set_exif(None);
    // img-parts re-infers some VP8X flags but leaves XMP (bit 2) and EXIF (bit 3) set: clear them
    for c in w.chunks_mut().iter_mut().filter(|c| c.id() == CHUNK_VP8X) {
        if let Some(d) = c.content().data().filter(|d| !d.is_empty()) {
            let mut d = d.to_vec();
            d[0] &= !0x0C;
            *c = RiffChunk::new(CHUNK_VP8X, RiffContent::Data(Bytes::from(d)));
        }
    }
    Ok(w.encoder().bytes().to_vec())
}
