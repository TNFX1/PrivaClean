//! Fixture builders shared by the integration tests.
#![allow(dead_code)]

/// One IFD entry: tag, TIFF type (2 ASCII, 3 SHORT, 4 LONG, 5 RATIONAL), count, big-endian payload.
struct Entry(u16, u16, u32, Vec<u8>);

fn ascii(tag: u16, s: &str) -> Entry {
    let mut v = s.as_bytes().to_vec();
    v.push(0);
    Entry(tag, 2, v.len() as u32, v)
}
fn short(tag: u16, n: u16) -> Entry {
    Entry(tag, 3, 1, n.to_be_bytes().to_vec())
}
fn long(tag: u16, n: u32) -> Entry {
    Entry(tag, 4, 1, n.to_be_bytes().to_vec())
}
fn rationals(tag: u16, vals: &[(u32, u32)]) -> Entry {
    let mut v = Vec::new();
    for (a, b) in vals {
        v.extend_from_slice(&a.to_be_bytes());
        v.extend_from_slice(&b.to_be_bytes());
    }
    Entry(tag, 5, vals.len() as u32, v)
}

fn ifd_size(e: &[Entry]) -> u32 {
    let data: u32 = e.iter().map(|x| if x.3.len() > 4 { (x.3.len() as u32 + 1) & !1 } else { 0 }).sum();
    2 + 12 * e.len() as u32 + 4 + data
}

fn write_ifd(out: &mut Vec<u8>, mut e: Vec<Entry>) {
    e.sort_by_key(|x| x.0);
    let start = out.len() as u32;
    let mut data_at = start + 2 + 12 * e.len() as u32 + 4;
    let mut data = Vec::new();
    out.extend_from_slice(&(e.len() as u16).to_be_bytes());
    for Entry(tag, ty, count, payload) in &e {
        out.extend_from_slice(&tag.to_be_bytes());
        out.extend_from_slice(&ty.to_be_bytes());
        out.extend_from_slice(&count.to_be_bytes());
        if payload.len() <= 4 {
            let mut p = payload.clone();
            p.resize(4, 0);
            out.extend_from_slice(&p);
        } else {
            out.extend_from_slice(&data_at.to_be_bytes());
            data.extend_from_slice(payload);
            if payload.len() % 2 == 1 {
                data.push(0);
            }
            data_at = start + 2 + 12 * e.len() as u32 + 4 + data.len() as u32;
        }
    }
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&data);
}

fn dms(v: f64) -> [(u32, u32); 3] {
    let v = v.abs();
    let d = v.trunc();
    let m = ((v - d) * 60.0).trunc();
    let s = ((v - d) * 60.0 - m) * 60.0;
    [(d as u32, 1), (m as u32, 1), ((s * 10000.0).round() as u32, 10000)]
}

/// A big-endian TIFF/EXIF blob (no `Exif\0\0` prefix) with IFD0, the Exif IFD and, if given, GPS.
pub fn exif_blob(make: &str, model: &str, taken: &str, gps: Option<(f64, f64)>, orientation: u16) -> Vec<u8> {
    let exif_ifd = vec![ascii(0x9003, taken)];
    let gps_ifd = gps.map(|(lat, lon)| {
        vec![
            ascii(1, if lat < 0.0 { "S" } else { "N" }),
            rationals(2, &dms(lat)),
            ascii(3, if lon < 0.0 { "W" } else { "E" }),
            rationals(4, &dms(lon)),
        ]
    });
    let mut ifd0 = vec![ascii(0x010F, make), ascii(0x0110, model), short(0x0112, orientation), long(0x8769, 0)];
    if gps_ifd.is_some() {
        ifd0.push(long(0x8825, 0));
    }
    let exif_at = 8 + ifd_size(&ifd0);
    let gps_at = exif_at + ifd_size(&exif_ifd);
    for e in ifd0.iter_mut() {
        if e.0 == 0x8769 {
            e.3 = exif_at.to_be_bytes().to_vec();
        }
        if e.0 == 0x8825 {
            e.3 = gps_at.to_be_bytes().to_vec();
        }
    }
    let mut out = b"MM\0\x2a\0\0\0\x08".to_vec();
    write_ifd(&mut out, ifd0);
    write_ifd(&mut out, exif_ifd);
    if let Some(g) = gps_ifd {
        write_ifd(&mut out, g);
    }
    out
}

/// `Exif\0\0` + blob, the payload of a JPEG APP1 segment.
pub fn app1(tiff: &[u8]) -> Vec<u8> {
    let mut v = b"Exif\0\0".to_vec();
    v.extend_from_slice(tiff);
    v
}

pub fn phone_exif() -> Vec<u8> {
    exif_blob("Apple", "iPhone 15 Pro", "2026:11:12 21:43:10", Some((41.0082, 28.9784)), 6)
}
