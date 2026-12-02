//! EXIF (TIFF) blobs: what they reveal, and the one-tag blob we write back.

use crate::model::{Category, Error, Field, Result};
use exif::{In, Reader, Tag, Value};

/// Tags that describe the picture itself, not the person: never reported.
const TECHNICAL: &[Tag] = &[
    Tag::Orientation,
    Tag::XResolution,
    Tag::YResolution,
    Tag::ResolutionUnit,
    Tag::ColorSpace,
    Tag::PixelXDimension,
    Tag::PixelYDimension,
    Tag::ExifVersion,
    Tag::FlashpixVersion,
    Tag::ComponentsConfiguration,
    Tag::YCbCrPositioning,
    Tag::ExifIFDPointer,
    Tag::GPSInfoIFDPointer,
    Tag::InteropIFDPointer,
    Tag::JPEGInterchangeFormat,
    Tag::JPEGInterchangeFormatLength,
    Tag::GPSVersionID,
    Tag::InteroperabilityIndex,
    Tag::InteroperabilityVersion,
];

const NAMED: &[(Tag, Category, &str)] = &[
    (Tag::Make, Category::Device, "camera_make"),
    (Tag::Model, Category::Device, "camera_model"),
    (Tag::LensMake, Category::Device, "lens_make"),
    (Tag::LensModel, Category::Device, "lens_model"),
    (Tag::BodySerialNumber, Category::Device, "serial_number"),
    (Tag::LensSerialNumber, Category::Device, "lens_serial_number"),
    (Tag::CameraOwnerName, Category::People, "owner"),
    (Tag::Artist, Category::People, "artist"),
    (Tag::Copyright, Category::People, "copyright"),
    (Tag::DateTimeOriginal, Category::Time, "taken"),
    (Tag::DateTimeDigitized, Category::Time, "digitized"),
    (Tag::DateTime, Category::Time, "modified"),
    (Tag::OffsetTime, Category::Time, "timezone"),
    (Tag::OffsetTimeOriginal, Category::Time, "timezone"),
    (Tag::OffsetTimeDigitized, Category::Time, "timezone"),
    (Tag::Software, Category::Software, "software"),
    (Tag::ImageDescription, Category::Other, "description"),
    (Tag::UserComment, Category::Other, "user_comment"),
    (Tag::ImageUniqueID, Category::Other, "unique_id"),
];

pub fn exif_fields(tiff: &[u8]) -> Result<Vec<Field>> {
    let exif = Reader::new().read_raw(tiff.to_vec()).map_err(|e| Error::Malformed(format!("EXIF: {e}")))?;
    let mut out: Vec<Field> = Vec::new();
    let mut push = |f: Field| {
        if !out.contains(&f) {
            out.push(f);
        }
    };
    let mut thumbnail = false;
    for f in exif.fields() {
        if f.ifd_num == In::THUMBNAIL {
            thumbnail = true;
            continue;
        }
        if TECHNICAL.contains(&f.tag) || f.tag.to_string().starts_with("GPS") {
            continue;
        }
        let value = f.display_value().to_string().trim_matches('"').trim().to_string();
        match NAMED.iter().find(|(t, _, _)| *t == f.tag) {
            Some((t, cat, key)) => {
                let value = if *cat == Category::Time
                    && *t != Tag::OffsetTime
                    && *t != Tag::OffsetTimeOriginal
                    && *t != Tag::OffsetTimeDigitized
                {
                    exif_time(&value)
                } else {
                    value
                };
                push(Field::new(*cat, *key, value))
            }
            None => push(Field::new(Category::Other, f.tag.to_string(), value)),
        }
    }
    if let (Some(lat), Some(lon)) = (
        coord(&exif, Tag::GPSLatitude, Tag::GPSLatitudeRef, b'S'),
        coord(&exif, Tag::GPSLongitude, Tag::GPSLongitudeRef, b'W'),
    ) {
        push(Field::new(Category::Location, "gps", format!("{lat:.4}, {lon:.4}")));
        if let Some(place) = crate::geo::nearest_place(lat, lon) {
            push(Field::new(Category::Location, "place", place));
        }
    }
    if let Some(m) = altitude(&exif) {
        push(Field::new(Category::Location, "gps_altitude", format!("{m:.1} m")));
    }
    if thumbnail {
        push(Field::new(Category::Other, "thumbnail", "present"));
    }
    Ok(out)
}

/// "2026:11:12 21:43:10" (or the display form "2026-11-12 21:43:10") → "2026-11-12 21:43".
fn exif_time(v: &str) -> String {
    let v = if v.as_bytes().get(4) == Some(&b':') { v.replacen(':', "-", 2) } else { v.to_string() };
    match v.get(..16) {
        Some(s) => s.to_string(),
        None => v, // shorter, or 16 is inside a multi-byte character
    }
}

/// Metres, negative below sea level; "m" reads the same in every UI language.
fn altitude(exif: &exif::Exif) -> Option<f64> {
    let Value::Rational(r) = &exif.get_field(Tag::GPSAltitude, In::PRIMARY)?.value else { return None };
    let r = r.first().filter(|r| r.denom != 0)?;
    let below = matches!(exif.get_field(Tag::GPSAltitudeRef, In::PRIMARY).map(|f| &f.value), Some(Value::Byte(b)) if b.first() == Some(&1));
    Some(if below { -r.to_f64() } else { r.to_f64() })
}

fn coord(exif: &exif::Exif, tag: Tag, ref_tag: Tag, negative: u8) -> Option<f64> {
    let Value::Rational(r) = &exif.get_field(tag, In::PRIMARY)?.value else { return None };
    if r.len() < 3 || r.iter().any(|x| x.denom == 0) {
        return None;
    }
    let v = r[0].to_f64() + r[1].to_f64() / 60.0 + r[2].to_f64() / 3600.0;
    let neg = matches!(&exif.get_field(ref_tag, In::PRIMARY).map(|f| &f.value), Some(Value::Ascii(a)) if a.first().and_then(|s| s.first()) == Some(&negative));
    Some(if neg { -v } else { v })
}

/// Like `exif_fields`, but a blob too broken to read is still reported (as Other/exif), so the
/// file can be cleaned anyway: the cleaners remove the whole blob without parsing it.
pub fn exif_fields_lenient(tiff: &[u8]) -> Vec<Field> {
    exif_fields(tiff).unwrap_or_else(|_| vec![Field::new(Category::Other, "exif", "present")])
}

pub fn orientation(tiff: &[u8]) -> Option<u16> {
    let exif = Reader::new().read_raw(tiff.to_vec()).ok()?;
    exif.get_field(Tag::Orientation, In::PRIMARY)?.value.get_uint(0).map(|n| n as u16)
}

/// A big-endian TIFF holding only IFD0 / Orientation, so a cleaned photo still displays upright.
pub fn minimal_exif(orientation: u16) -> Vec<u8> {
    let mut v = b"MM\0\x2a\0\0\0\x08".to_vec();
    v.extend_from_slice(&1u16.to_be_bytes());
    v.extend_from_slice(&0x0112u16.to_be_bytes());
    v.extend_from_slice(&3u16.to_be_bytes());
    v.extend_from_slice(&1u32.to_be_bytes());
    v.extend_from_slice(&orientation.to_be_bytes());
    v.extend_from_slice(&[0, 0]);
    v.extend_from_slice(&0u32.to_be_bytes());
    v
}
