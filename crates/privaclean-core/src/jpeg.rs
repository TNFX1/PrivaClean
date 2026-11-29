//! JPEG: drop metadata segments without touching the compressed image data.

use crate::exif::{exif_fields_lenient, minimal_exif, orientation};
use crate::model::{Category, Error, Field, Result, Scan};
use img_parts::jpeg::{Jpeg, JpegSegment};
use img_parts::Bytes;

const EXIF: &[u8] = b"Exif\0\0";
const XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const XMP_EXT: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";
const MPF: &[u8] = b"MPF\0";
const APP1: u8 = 0xE1;
const APP2: u8 = 0xE2;
const APP13: u8 = 0xED;
const APP14: u8 = 0xEE;
const COM: u8 = 0xFE;
const ADOBE: &[u8] = b"Adobe";

fn parse(bytes: &[u8]) -> Result<Jpeg> {
    let end = image_end(bytes).ok_or_else(|| Error::Malformed("JPEG: no end of image".into()))?;
    let j =
        Jpeg::from_bytes(Bytes::copy_from_slice(&bytes[..end])).map_err(|e| Error::Malformed(format!("JPEG: {e}")))?;
    if !j.segments().iter().any(|s| s.marker() == 0xDA) {
        return Err(Error::Malformed("JPEG: no image data".into()));
    }
    Ok(j)
}

/// Length of the first image, SOI through its EOI. Anything after it is a second picture
/// (depth map, MPF) or junk. Walks the segments; inside scan data only `FF D9` ends the image
/// (`FF 00` is stuffing, `FF D0..D7` restarts, other markers start the next progressive pass).
fn image_end(b: &[u8]) -> Option<usize> {
    let mut i = 2;
    loop {
        if *b.get(i)? != 0xFF {
            return None;
        }
        let m = *b.get(i + 1)?;
        if m == 0xFF {
            i += 1; // fill byte
            continue;
        }
        if m == 0xD9 {
            return Some(i + 2);
        }
        let len = u16::from_be_bytes([*b.get(i + 2)?, *b.get(i + 3)?]) as usize;
        i += 2 + len;
        if m == 0xDA {
            loop {
                if *b.get(i)? == 0xFF && !matches!(*b.get(i + 1)?, 0x00 | 0xD0..=0xD7) {
                    break;
                }
                i += 1;
            }
        }
    }
}

pub fn scan(bytes: &[u8]) -> Result<Scan> {
    let j = parse(bytes)?;
    let mut s = Scan::default();
    let mut extra = image_end(bytes).is_some_and(|e| e < bytes.len());
    for seg in j.segments() {
        let c = seg.contents();
        match seg.marker() {
            APP1 if c.starts_with(EXIF) => s.fields.extend(exif_fields_lenient(&c[EXIF.len()..])),
            APP1 if c.starts_with(XMP) => s.fields.push(Field::new(
                Category::People,
                "xmp",
                crate::xmp::summary(&String::from_utf8_lossy(&c[XMP.len()..])),
            )),
            APP1 if c.starts_with(XMP_EXT) => {}
            APP2 if c.starts_with(MPF) => extra = true,
            APP13 => s.fields.push(Field::new(Category::Other, "iptc", "present")),
            COM => s.fields.push(Field::new(Category::Other, "comment", String::from_utf8_lossy(c).trim().to_string())),
            APP14 if c.starts_with(ADOBE) => {}
            0xE3..=0xEC | 0xEE | 0xEF => {
                s.fields.push(Field::new(Category::Other, format!("app{}", seg.marker() - 0xE0), "present"))
            }
            _ => {}
        }
    }
    if extra {
        s.fields.push(Field::new(Category::Other, "extra_images", "present"));
    }
    Ok(s)
}

pub fn clean(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut j = parse(bytes)?;
    let orient = j
        .segments()
        .iter()
        .find(|s| s.marker() == APP1 && s.contents().starts_with(EXIF))
        .and_then(|s| orientation(&s.contents()[EXIF.len()..]))
        .filter(|&o| o != 1);
    j.segments_mut().retain(|s| match s.marker() {
        APP1 | APP13 | COM | 0xE3..=0xEC | 0xEF => false,
        APP2 => !s.contents().starts_with(MPF),
        APP14 => s.contents().starts_with(ADOBE), // colour-transform flag, not personal
        _ => true,
    });
    if let Some(o) = orient {
        let mut payload = EXIF.to_vec();
        payload.extend_from_slice(&minimal_exif(o));
        // after APP0 (JFIF) when present, else right after SOI
        let at = usize::from(j.segments().first().is_some_and(|s| s.marker() == 0xE0));
        j.segments_mut().insert(at, JpegSegment::new_with_contents(APP1, Bytes::from(payload)));
    }
    // parse() cut the input at the first image's EOI, so trailing pictures are already gone. On malformed input
    // img-parts can still write bytes past what image_end() calls the end (a stray FF D9 kept inside scan data);
    // cut there too, so the output is one image by the same rule scan() uses.
    let mut out = j.encoder().bytes().to_vec();
    let end = image_end(&out).ok_or_else(|| Error::Malformed("JPEG: no end of image".into()))?;
    out.truncate(end);
    Ok(out)
}
