//! ISO base media files: HEIC/HEIF/AVIF photos and MP4/MOV videos.
//!
//! Metadata is blanked where it lies instead of being cut out: a box becomes a zero-filled `free` box,
//! an EXIF/XMP item gets empty bytes of the same length, creation times become zero. No offset in the
//! file moves, so the picture and sound data are copied untouched, and a video of any size is copied
//! from disk rather than loaded. Only the small metadata boxes (`moov`, `meta`) are read into memory.

use crate::exif::exif_fields_lenient;
use crate::model::{Category, Error, Field, Result, Scan, Warning};
use std::io::{Cursor, Read, Seek, SeekFrom};

/// `moov` or `meta` larger than this is refused (a two-hour phone video has a few MB).
const BOX_LIMIT: u64 = 256 << 20;
/// EXIF/XMP items larger than this are refused.
const ITEM_LIMIT: u64 = 64 << 20;
const XMP_UUID: [u8; 16] =
    [0xBE, 0x7A, 0xCF, 0xCB, 0x97, 0xA9, 0x42, 0xE8, 0x9C, 0x71, 0x99, 0x94, 0x91, 0xE3, 0xAF, 0xAC];
/// Big-endian TIFF with an empty IFD0: what a blanked EXIF item holds, so readers still find a valid blob.
const EMPTY_TIFF: &[u8] = b"MM\0\x2a\0\0\0\x08\0\0\0\0\0\0";

/// Bytes to write at an absolute file offset; never changes the file's length.
#[derive(Debug)]
pub struct Patch {
    pub at: u64,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct Plan {
    pub scan: Scan,
    pub patches: Vec<Patch>,
}

fn bad(what: &str) -> Error {
    Error::Malformed(format!("ISO media: {what}"))
}

fn be(b: &[u8]) -> u64 {
    b.iter().fold(0, |n, &x| n << 8 | x as u64)
}

/// A box inside an in-memory buffer: absolute file offsets of the box and its payload.
#[derive(Clone, Copy)]
struct Bx {
    kind: [u8; 4],
    start: usize, // index into the buffer
    body: usize,
    end: usize,
}

/// The child boxes of `buf[from..to]`.
fn children(buf: &[u8], from: usize, to: usize) -> Result<Vec<Bx>> {
    let mut out = Vec::new();
    let mut i = from;
    while i < to {
        if to - i < 8 {
            return Err(bad("box header cut short"));
        }
        let mut size = be(&buf[i..i + 4]);
        let kind: [u8; 4] = buf[i + 4..i + 8].try_into().unwrap();
        let mut head = 8;
        if size == 1 {
            if to - i < 16 {
                return Err(bad("box header cut short"));
            }
            size = be(&buf[i + 8..i + 16]);
            head = 16;
        } else if size == 0 {
            size = (to - i) as u64;
        }
        if size < head as u64 || size > (to - i) as u64 {
            return Err(bad("box size out of range"));
        }
        let end = i + size as usize;
        out.push(Bx { kind, start: i, body: i + head, end });
        i = end;
    }
    Ok(out)
}

/// Every top-level box, read by seeking; returns (kind, start, header length, size).
/// (kind, start, header length, size)
type TopBox = ([u8; 4], u64, u64, u64);

fn top_level<R: Read + Seek>(r: &mut R, len: u64) -> Result<Vec<TopBox>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < len {
        if len - at < 8 {
            return Err(bad("box header cut short"));
        }
        r.seek(SeekFrom::Start(at))?;
        let mut h = [0u8; 16];
        r.read_exact(&mut h[..8])?;
        let mut size = be(&h[..4]);
        let kind: [u8; 4] = h[4..8].try_into().unwrap();
        let mut head = 8;
        if size == 1 {
            if len - at < 16 {
                return Err(bad("box header cut short"));
            }
            r.read_exact(&mut h[8..16])?;
            size = be(&h[8..16]);
            head = 16;
        } else if size == 0 {
            size = len - at;
        }
        if size < head || size > len - at {
            return Err(bad("box size out of range"));
        }
        out.push((kind, at, head, size));
        at += size;
    }
    if out.first().is_none_or(|b| &b.0 != b"ftyp") {
        return Err(bad("no ftyp box first"));
    }
    Ok(out)
}

fn read_at<R: Read + Seek>(r: &mut R, at: u64, n: u64, limit: u64) -> Result<Vec<u8>> {
    if n > limit {
        return Err(Error::TooLarge);
    }
    r.seek(SeekFrom::Start(at))?;
    let mut v = vec![0; n as usize];
    r.read_exact(&mut v)?;
    Ok(v)
}

/// Scan a file and list what cleaning it would overwrite.
pub fn plan<R: Read + Seek>(r: &mut R, len: u64) -> Result<Plan> {
    let mut p = Plan::default();
    for (kind, start, head, size) in top_level(r, len)? {
        match &kind {
            b"moov" => {
                let buf = read_at(r, start, size, BOX_LIMIT)?;
                movie(&mut p, &buf, start, head as usize)?;
            }
            b"meta" => {
                let buf = read_at(r, start, size, BOX_LIMIT)?;
                let b = Bx { kind, start: 0, body: head as usize, end: buf.len() };
                if handler(&buf, b)? == Some(*b"pict") {
                    items(&mut p, r, len, &buf, start, b)?;
                } else {
                    tags(&mut p, &buf, b)?;
                    free(&mut p, &buf, start, b);
                }
            }
            b"udta" | b"uuid" => {
                let buf = read_at(r, start, size, BOX_LIMIT)?;
                let b = Bx { kind, start: 0, body: head as usize, end: buf.len() };
                if &kind == b"udta" {
                    tags(&mut p, &buf, b)?;
                    free(&mut p, &buf, start, b);
                } else {
                    xmp_uuid(&mut p, &buf, start, b);
                }
            }
            _ => {}
        }
    }
    dedupe(&mut p.scan.fields);
    Ok(p)
}

fn dedupe(fields: &mut Vec<Field>) {
    let mut seen = Vec::new();
    fields.retain(|f| {
        let new = !seen.contains(f);
        if new {
            seen.push(f.clone());
        }
        new
    });
}

/// Overwrite a whole box with a zero-filled `free` box of the same size.
fn free(p: &mut Plan, buf: &[u8], base: u64, b: Bx) {
    let mut bytes = vec![0; b.end - b.start];
    bytes[..4].copy_from_slice(&buf[b.start..b.start + 4]); // same size field (1 for 64-bit sizes)
    bytes[4..8].copy_from_slice(b"free");
    if b.body - b.start == 16 {
        bytes[8..16].copy_from_slice(&buf[b.start + 8..b.start + 16]);
    }
    p.patches.push(Patch { at: base + b.start as u64, bytes });
}

fn xmp_uuid(p: &mut Plan, buf: &[u8], base: u64, b: Bx) {
    if buf.get(b.body..b.body + 16) == Some(&XMP_UUID[..]) {
        let xml = String::from_utf8_lossy(&buf[b.body + 16..b.end]);
        p.scan.fields.push(Field::new(Category::People, "xmp", crate::xmp::summary(&xml)));
        free(p, buf, base, b);
    }
}

// ---------- videos: moov ----------

fn movie(p: &mut Plan, buf: &[u8], base: u64, head: usize) -> Result<()> {
    for c in children(buf, head, buf.len())? {
        match &c.kind {
            b"mvhd" => times(p, buf, base, c, true)?,
            b"trak" => track(p, buf, base, c)?,
            b"udta" | b"meta" => {
                tags(p, buf, c)?;
                free(p, buf, base, c);
            }
            b"uuid" => xmp_uuid(p, buf, base, c),
            _ => {}
        }
    }
    Ok(())
}

fn track(p: &mut Plan, buf: &[u8], base: u64, t: Bx) -> Result<()> {
    for c in children(buf, t.body, t.end)? {
        match &c.kind {
            b"tkhd" => times(p, buf, base, c, false)?,
            b"udta" | b"meta" => {
                tags(p, buf, c)?;
                free(p, buf, base, c);
            }
            b"uuid" => xmp_uuid(p, buf, base, c),
            b"mdia" => {
                for m in children(buf, c.body, c.end)? {
                    match &m.kind {
                        b"mdhd" => times(p, buf, base, m, false)?,
                        b"minf" => telemetry(p, buf, m)?,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// GoPro / 360-camera GPS tracks: samples inside the media data, which only re-encoding could remove.
fn telemetry(p: &mut Plan, buf: &[u8], minf: Bx) -> Result<()> {
    let Some(stbl) = children(buf, minf.body, minf.end)?.into_iter().find(|b| &b.kind == b"stbl") else {
        return Ok(());
    };
    let Some(stsd) = children(buf, stbl.body, stbl.end)?.into_iter().find(|b| &b.kind == b"stsd") else {
        return Ok(());
    };
    if stsd.end - stsd.body < 8 {
        return Ok(());
    }
    for e in children(buf, stsd.body + 8, stsd.end)? {
        if matches!(&e.kind, b"gpmd" | b"camm") && !p.scan.warnings.contains(&Warning::VideoGpsTrack) {
            p.scan.warnings.push(Warning::VideoGpsTrack);
        }
    }
    Ok(())
}

/// mvhd / tkhd / mdhd: creation and modification time, seconds since 1904. Reported from mvhd only.
fn times(p: &mut Plan, buf: &[u8], base: u64, b: Bx, report: bool) -> Result<()> {
    let body = &buf[b.body..b.end];
    let (at, width) = match body.first() {
        Some(0) => (4, 4),
        Some(1) => (4, 8),
        _ => return Ok(()), // unknown version: leave it
    };
    if body.len() < at + 2 * width {
        return Err(bad("header box cut short"));
    }
    let created = be(&body[at..at + width]);
    let modified = be(&body[at + width..at + 2 * width]);
    if created == 0 && modified == 0 {
        return Ok(());
    }
    if report {
        if let Some(t) = mac_time(if created != 0 { created } else { modified }) {
            p.scan.fields.push(Field::new(Category::Time, "created", t));
        }
    } else if !p.scan.fields.iter().any(|f| f.key == "created") {
        // a track keeps a date the movie header did not: still personal, still removed
        p.scan.fields.push(Field::new(Category::Time, "created", mac_time(created.max(modified)).unwrap_or_default()));
    }
    p.patches.push(Patch { at: base + (b.body + at) as u64, bytes: vec![0; 2 * width] });
    Ok(())
}

/// Seconds since 1904-01-01 UTC → "YYYY-MM-DD HH:MM".
fn mac_time(secs: u64) -> Option<String> {
    let unix = secs.checked_sub(2_082_844_800)? as i64;
    let (days, rem) = (unix.div_euclid(86_400), unix.rem_euclid(86_400));
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    if !(1904..=9999).contains(&y) {
        return None;
    }
    Some(format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rem / 3600, rem % 3600 / 60))
}

// ---------- tags inside udta / meta ----------

/// Plain-language key for a QuickTime / iTunes tag name or an Apple `keys` entry.
fn tag_key(name: &str) -> (Category, &'static str) {
    let n = name.trim_start_matches("com.apple.quicktime.").trim_start_matches('©').to_ascii_lowercase();
    match n.as_str() {
        "location.iso6709" | "location" | "xyz" => (Category::Location, "gps"),
        "location.name" => (Category::Location, "place"),
        "make" | "mak" => (Category::Device, "camera_make"),
        "model" | "mod" => (Category::Device, "camera_model"),
        "software" | "swr" | "too" | "encoder" | "enc" => (Category::Software, "software"),
        "creationdate" | "day" | "date" | "creation_time" => (Category::Time, "created"),
        "author" | "aut" | "art" | "artist" => (Category::People, "author"),
        "copyright" | "cpy" => (Category::People, "copyright"),
        "comment" | "cmt" => (Category::Other, "comment"),
        "description" | "des" => (Category::Other, "description"),
        "title" | "nam" => (Category::Other, "title"),
        _ => (Category::Other, "app_data"),
    }
}

fn push_tag(p: &mut Plan, name: &str, value: String) {
    let (cat, key) = tag_key(name);
    let value = if key == "gps" {
        match iso6709(&value) {
            Some((lat, lon)) => {
                p.scan.fields.push(Field::new(Category::Location, "gps", format!("{lat:.4}, {lon:.4}")));
                if let Some(place) = crate::geo::nearest_place(lat, lon) {
                    p.scan.fields.push(Field::new(Category::Location, "place", place));
                }
                return;
            }
            None => value,
        }
    } else if key == "created" && value.as_bytes().get(10) == Some(&b'T') {
        value.replacen('T', " ", 1).chars().take(16).collect() // ISO 8601 → same form as the header time
    } else if key == "app_data" {
        "present".to_string()
    } else {
        value
    };
    p.scan.fields.push(Field::new(cat, key, value));
}

/// "+40.9900+029.0300+012.000/" → (40.99, 29.03).
fn iso6709(s: &str) -> Option<(f64, f64)> {
    let s = s.trim().trim_end_matches('/');
    let mut parts = Vec::new();
    let mut cur = String::new();
    for ch in s.chars() {
        if (ch == '+' || ch == '-') && !cur.is_empty() {
            parts.push(std::mem::take(&mut cur));
        }
        cur.push(ch);
    }
    parts.push(cur);
    let lat: f64 = parts.first()?.parse().ok()?;
    let lon: f64 = parts.get(1)?.parse().ok()?;
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).trim_matches(char::from(0)).trim().to_string()
}

/// What a `udta` or non-picture `meta` box holds. Anything unnamed is reported as app data, so the
/// report never shows less than cleaning removes.
fn tags(p: &mut Plan, buf: &[u8], b: Bx) -> Result<()> {
    let mut body = b.body;
    if &b.kind == b"meta" && buf.get(b.body + 4..b.body + 8) != Some(b"hdlr") {
        body += 4; // ISO meta is a full box; QuickTime's is not
    }
    let kids = match children(buf, body.min(b.end), b.end) {
        Ok(k) => k,
        Err(_) if b.end > b.body => {
            p.scan.fields.push(Field::new(Category::Other, "app_data", "present"));
            return Ok(());
        }
        Err(e) => return Err(e),
    };
    let keys: Vec<String> = kids.iter().find(|k| &k.kind == b"keys").map(|k| key_names(buf, *k)).unwrap_or_default();
    for k in kids {
        let data = &buf[k.body..k.end];
        match &k.kind {
            b"hdlr" | b"keys" | b"free" | b"skip" | b"pad " => {}
            b"ilst" => {
                for item in children(buf, k.body, k.end).unwrap_or_default() {
                    let idx = be(&item.kind) as usize;
                    let name = if idx >= 1 && idx <= keys.len() {
                        keys[idx - 1].clone()
                    } else if item.kind[0] == 0xA9 {
                        format!("©{}", String::from_utf8_lossy(&item.kind[1..]))
                    } else {
                        String::from_utf8_lossy(&item.kind).into_owned()
                    };
                    let value = children(buf, item.body, item.end)
                        .unwrap_or_default()
                        .into_iter()
                        .find(|d| &d.kind == b"data" && d.end - d.body >= 8)
                        .map(|d| text(&buf[d.body + 8..d.end]))
                        .unwrap_or_default();
                    push_tag(p, &name, value);
                }
            }
            b"loci" => match loci(data) {
                Some((lat, lon)) => push_tag(p, "location", format!("{lat:+}{lon:+}/")),
                None => p.scan.fields.push(Field::new(Category::Location, "gps", "present")),
            },
            b"meta" | b"udta" => tags(p, buf, k)?,
            kind if kind[0] == 0xA9 => {
                // QuickTime text atom: u16 length, u16 language, text
                let name = format!("©{}", String::from_utf8_lossy(&kind[1..]));
                let value = if data.len() >= 4 {
                    text(&data[4..(4 + be(&data[..2]) as usize).min(data.len())])
                } else {
                    String::new()
                };
                push_tag(p, &name, value);
            }
            _ => push_tag(p, "", String::new()),
        }
    }
    Ok(())
}

fn key_names(buf: &[u8], k: Bx) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = k.body + 8; // version/flags, entry count
    while i + 8 <= k.end {
        let size = be(&buf[i..i + 4]) as usize;
        if size < 8 || i + size > k.end {
            break;
        }
        out.push(String::from_utf8_lossy(&buf[i + 8..i + size]).into_owned());
        i += size;
    }
    out
}

/// 3GPP `loci`: version/flags, language, name, role, longitude, latitude, altitude (16.16 fixed).
fn loci(b: &[u8]) -> Option<(f64, f64)> {
    let name_end = 6 + b.get(6..)?.iter().position(|&c| c == 0)?;
    let f = b.get(name_end + 2..name_end + 10)?;
    let fixed = |x: &[u8]| i32::from_be_bytes(x.try_into().unwrap()) as f64 / 65536.0;
    let (lon, lat) = (fixed(&f[..4]), fixed(&f[4..8]));
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}

// ---------- photos: meta items ----------

fn handler(buf: &[u8], meta: Bx) -> Result<Option<[u8; 4]>> {
    let from = (meta.body + 4).min(meta.end);
    Ok(children(buf, from, meta.end)?
        .into_iter()
        .find(|b| &b.kind == b"hdlr")
        .and_then(|h| buf.get(h.body + 8..h.body + 12))
        .map(|t| t.try_into().unwrap()))
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Exif,
    Xmp,
    C2pa,
}

struct Extent {
    at: u64, // absolute file offset
    len: u64,
}

fn items<R: Read + Seek>(p: &mut Plan, r: &mut R, file_len: u64, buf: &[u8], base: u64, meta: Bx) -> Result<()> {
    let kids = children(buf, meta.body + 4, meta.end)?;
    let mut wanted: Vec<(u32, Kind)> = Vec::new();
    if let Some(iinf) = kids.iter().find(|b| &b.kind == b"iinf") {
        let skip = if buf.get(iinf.body) == Some(&0) { 6 } else { 8 };
        for e in children(buf, (iinf.body + skip).min(iinf.end), iinf.end)?.into_iter().filter(|e| &e.kind == b"infe") {
            if let Some(w) = infe(&buf[e.body..e.end]) {
                wanted.push(w);
            }
        }
    }
    if wanted.is_empty() {
        return Ok(());
    }
    let idat = kids.iter().find(|b| &b.kind == b"idat").map(|b| (base + b.body as u64, (b.end - b.body) as u64));
    let iloc = kids.iter().find(|b| &b.kind == b"iloc").ok_or_else(|| bad("items without iloc"))?;
    let locs = iloc_entries(&buf[iloc.body..iloc.end])?;
    for (id, kind) in wanted {
        let Some(&(_, method, base_off, ref extents)) = locs.iter().find(|l| l.0 == id) else { continue };
        let mut ext = Vec::new();
        for &(off, len) in extents {
            let (at, len) = match method {
                0 => {
                    let at = base_off.checked_add(off).ok_or_else(|| bad("item offset"))?;
                    (at, if len == 0 { file_len.saturating_sub(at) } else { len })
                }
                1 => {
                    let (start, size) = idat.ok_or_else(|| bad("item in missing idat"))?;
                    let rel = base_off.checked_add(off).ok_or_else(|| bad("item offset"))?;
                    (start + rel, if len == 0 { size.saturating_sub(rel) } else { len })
                }
                _ => return Err(bad("item stored by reference")),
            };
            if at.checked_add(len).is_none_or(|e| e > file_len) {
                return Err(bad("item outside the file"));
            }
            ext.push(Extent { at, len });
        }
        let total: u64 = ext.iter().map(|e| e.len).sum();
        if total > ITEM_LIMIT {
            return Err(Error::TooLarge);
        }
        let mut data = Vec::with_capacity(total as usize);
        for e in &ext {
            data.extend(read_at(r, e.at, e.len, ITEM_LIMIT)?);
        }
        if data.iter().all(|&b| b == 0) {
            continue; // already blank
        }
        let blank = match kind {
            Kind::Exif => {
                let off = data.get(..4).map(be).unwrap_or(0) as usize;
                let tiff = data.get(4 + off..).unwrap_or_default();
                if tiff.starts_with(EMPTY_TIFF) && tiff[EMPTY_TIFF.len()..].iter().all(|&b| b == 0) {
                    continue; // our own blank
                }
                p.scan.fields.extend(exif_fields_lenient(tiff));
                let mut v = vec![0; data.len()];
                if v.len() >= 4 + EMPTY_TIFF.len() {
                    v[4..4 + EMPTY_TIFF.len()].copy_from_slice(EMPTY_TIFF);
                }
                v
            }
            Kind::Xmp => {
                let xml = String::from_utf8_lossy(&data);
                p.scan.fields.push(Field::new(Category::People, "xmp", crate::xmp::summary(&xml)));
                vec![0; data.len()]
            }
            Kind::C2pa => {
                p.scan.fields.push(Field::new(Category::Other, "c2pa", "present"));
                vec![0; data.len()]
            }
        };
        let mut i = 0;
        for e in ext {
            p.patches.push(Patch { at: e.at, bytes: blank[i..i + e.len as usize].to_vec() });
            i += e.len as usize;
        }
    }
    Ok(())
}

/// `infe` version 2/3: the item id and whether it is metadata we clean.
fn infe(b: &[u8]) -> Option<(u32, Kind)> {
    let (id, rest) = match b.first()? {
        2 => (be(b.get(4..6)?) as u32, b.get(8..)?),
        3 => (be(b.get(4..8)?) as u32, b.get(10..)?),
        _ => return None,
    };
    let kind = rest.get(..4)?;
    let name_end = 4 + rest.get(4..)?.iter().position(|&c| c == 0)?;
    match kind {
        b"Exif" => Some((id, Kind::Exif)),
        b"mime" => {
            let ct = rest.get(name_end + 1..)?;
            let ct = String::from_utf8_lossy(&ct[..ct.iter().position(|&c| c == 0).unwrap_or(ct.len())])
                .to_ascii_lowercase();
            if ct.contains("rdf+xml") || ct.contains("xmp") {
                Some((id, Kind::Xmp))
            } else if ct.contains("c2pa") {
                Some((id, Kind::C2pa))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// `iloc`: (item id, construction method, base offset, [(extent offset, extent length)]).
/// (item id, construction method, base offset, [(extent offset, extent length)])
type Location = (u32, u8, u64, Vec<(u64, u64)>);

fn iloc_entries(b: &[u8]) -> Result<Vec<Location>> {
    let mut c = Cursor::new(b);
    let mut take = |n: usize| -> Result<u64> {
        let mut v = [0u8; 8];
        c.read_exact(&mut v[..n]).map_err(|_| bad("iloc cut short"))?;
        Ok(be(&v[..n]))
    };
    let version = take(1)? as u8;
    take(3)?;
    let sizes = take(1)?;
    let (off_size, len_size) = ((sizes >> 4) as usize, (sizes & 15) as usize);
    let sizes = take(1)?;
    let base_size = (sizes >> 4) as usize;
    let index_size = if version >= 1 { (sizes & 15) as usize } else { 0 };
    if [off_size, len_size, base_size, index_size].iter().any(|s| ![0, 4, 8].contains(s)) || version > 2 {
        return Err(bad("iloc field sizes"));
    }
    let count = take(if version < 2 { 2 } else { 4 })?;
    let mut out = Vec::new();
    for _ in 0..count {
        let id = take(if version < 2 { 2 } else { 4 })? as u32;
        let method = if version >= 1 { (take(2)? & 15) as u8 } else { 0 };
        take(2)?; // data reference index
        let base = take(base_size)?;
        let n = take(2)?;
        let mut ext = Vec::new();
        for _ in 0..n {
            take(index_size)?;
            ext.push((take(off_size)?, take(len_size)?));
        }
        out.push((id, method, base, ext));
    }
    Ok(out)
}

// ---------- in-memory API (tests, fuzzing) ----------

pub fn scan(bytes: &[u8]) -> Result<Scan> {
    Ok(plan(&mut Cursor::new(bytes), bytes.len() as u64)?.scan)
}

pub fn clean(bytes: &[u8]) -> Result<Vec<u8>> {
    let p = plan(&mut Cursor::new(bytes), bytes.len() as u64)?;
    let mut out = bytes.to_vec();
    for patch in p.patches {
        let at = patch.at as usize;
        out[at..at + patch.bytes.len()].copy_from_slice(&patch.bytes);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_epoch_dates() {
        assert_eq!(mac_time(2_082_844_800).as_deref(), Some("1970-01-01 00:00"));
        // 2026-11-12 21:43:00 UTC = unix 1_794_519_780
        assert_eq!(mac_time(1_794_519_780 + 2_082_844_800).as_deref(), Some("2026-11-12 21:43"));
        assert_eq!(mac_time(5), None);
    }

    #[test]
    fn iso6709_forms() {
        assert_eq!(iso6709("+40.9900+029.0300/"), Some((40.99, 29.03)));
        assert_eq!(iso6709("-33.8688+151.2093+012.345/"), Some((-33.8688, 151.2093)));
        assert_eq!(iso6709("junk"), None);
    }
}
