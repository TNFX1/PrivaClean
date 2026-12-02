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
            Entry(5, 1, 1, vec![0]), // GPSAltitudeRef: above sea level
            rationals(6, &[(125, 10)]),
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

/// A small real image: 16×8 gradient.
pub fn rgb_image() -> image::RgbImage {
    image::RgbImage::from_fn(16, 8, |x, y| image::Rgb([(x * 15) as u8, (y * 30) as u8, 128]))
}

pub fn plain_jpeg() -> Vec<u8> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90).encode_image(&rgb_image()).unwrap();
    out
}

/// `plain_jpeg()` with extra `(marker, payload)` segments inserted right after SOI.
pub fn jpeg_with(segments: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let base = plain_jpeg();
    let mut out = base[..2].to_vec();
    for (marker, payload) in segments {
        out.extend_from_slice(&[0xFF, *marker]);
        out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(payload);
    }
    out.extend_from_slice(&base[2..]);
    out
}

pub fn xmp_packet(author: &str) -> Vec<u8> {
    let mut v = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
    v.extend_from_slice(format!(r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:creator><rdf:Seq><rdf:li>{author}</rdf:li></rdf:Seq></dc:creator></rdf:Description></rdf:RDF></x:xmpmeta>"#).as_bytes());
    v
}

pub fn icc_segment() -> Vec<u8> {
    let mut v = b"ICC_PROFILE\0\x01\x01".to_vec();
    v.extend_from_slice(&[7u8; 64]);
    v
}

pub fn decode_rgb(bytes: &[u8]) -> Vec<u8> {
    image::load_from_memory(bytes).unwrap().to_rgb8().into_raw()
}

pub fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

pub fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut v = (data.len() as u32).to_be_bytes().to_vec();
    v.extend_from_slice(kind);
    v.extend_from_slice(data);
    let mut h = crc32fast::Hasher::new();
    h.update(kind);
    h.update(data);
    v.extend_from_slice(&h.finalize().to_be_bytes());
    v
}

pub fn plain_png() -> Vec<u8> {
    let mut out = Vec::new();
    rgb_image().write_with_encoder(image::codecs::png::PngEncoder::new(&mut out)).unwrap();
    out
}

/// `plain_png()` with extra raw chunks (from `png_chunk`) inserted right after IHDR.
pub fn png_with(chunks: &[Vec<u8>]) -> Vec<u8> {
    let base = plain_png();
    let ihdr_end = 8 + 8 + 13 + 4;
    let mut out = base[..ihdr_end].to_vec();
    for c in chunks {
        out.extend_from_slice(c);
    }
    out.extend_from_slice(&base[ihdr_end..]);
    out
}

pub fn plain_webp() -> Vec<u8> {
    let mut out = Vec::new();
    rgb_image().write_with_encoder(image::codecs::webp::WebPEncoder::new_lossless(&mut out)).unwrap();
    out
}

fn riff_chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend_from_slice(&(data.len() as u32).to_le_bytes());
    v.extend_from_slice(data);
    if data.len() % 2 == 1 {
        v.push(0);
    }
    v
}

/// `plain_webp()` rebuilt in extended (VP8X) form with the given optional chunks and flags set.
pub fn webp_extended(exif: Option<&[u8]>, xmp: Option<&[u8]>, icc: Option<&[u8]>) -> Vec<u8> {
    let base = plain_webp();
    let image_chunk = &base[12..]; // the VP8L chunk, already padded
    let flags = (icc.is_some() as u8) << 5 | (exif.is_some() as u8) << 3 | (xmp.is_some() as u8) << 2;
    let mut vp8x = vec![flags, 0, 0, 0];
    vp8x.extend_from_slice(&15u32.to_le_bytes()[..3]); // width - 1
    vp8x.extend_from_slice(&7u32.to_le_bytes()[..3]); // height - 1
    let mut body = b"WEBP".to_vec();
    body.extend(riff_chunk(b"VP8X", &vp8x));
    if let Some(i) = icc {
        body.extend(riff_chunk(b"ICCP", i));
    }
    body.extend_from_slice(image_chunk);
    if let Some(e) = exif {
        body.extend(riff_chunk(b"EXIF", e));
    }
    if let Some(x) = xmp {
        body.extend(riff_chunk(b"XMP ", x));
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

pub const CORE_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:creator>Efe</dc:creator><cp:lastModifiedBy>Efe</cp:lastModifiedBy><cp:revision>14</cp:revision><dcterms:created xsi:type="dcterms:W3CDTF">2026-11-12T21:43:10Z</dcterms:created></cp:coreProperties>"#;
pub const APP_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Template>Normal.dotm</Template><TotalTime>312</TotalTime><Application>Microsoft Office Word</Application><Company>PrivaApps</Company></Properties>"#;
pub const CUSTOM_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties"><property name="Client">ACME</property></Properties>"#;
pub const DOCUMENT_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Hello PrivaClean</w:t></w:r></w:p></w:body></w:document>"#;

/// A Word file from parts; content types and package rels are generated to match.
pub fn office_zip(main_type: &str, parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
    use std::io::Write;
    let mut ct = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="jpeg" ContentType="image/jpeg"/>"#,
    );
    let mut rels = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    for (i, (name, _)) in parts.iter().enumerate() {
        let (ty, rel) = match *name {
            "word/document.xml" | "xl/workbook.xml" | "ppt/presentation.xml" => (
                main_type.to_string(),
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument",
            ),
            "docProps/core.xml" => (
                "application/vnd.openxmlformats-package.core-properties+xml".into(),
                "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties",
            ),
            "docProps/app.xml" => (
                "application/vnd.openxmlformats-officedocument.extended-properties+xml".into(),
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties",
            ),
            "docProps/custom.xml" => (
                "application/vnd.openxmlformats-officedocument.custom-properties+xml".into(),
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties",
            ),
            _ => continue,
        };
        ct.push_str(&format!(r#"<Override PartName="/{name}" ContentType="{ty}"/>"#));
        rels.push_str(&format!(r#"<Relationship Id="rId{i}" Type="{rel}" Target="{name}"/>"#));
    }
    ct.push_str("</Types>");
    rels.push_str("</Relationships>");
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut buf);
    let opt = zip::write::SimpleFileOptions::default();
    for (name, data) in [("[Content_Types].xml", ct.into_bytes()), ("_rels/.rels", rels.into_bytes())]
        .into_iter()
        .chain(parts.iter().map(|(n, d)| (*n, d.clone())))
    {
        z.start_file(name, opt).unwrap();
        z.write_all(&data).unwrap();
    }
    z.finish().unwrap();
    buf.into_inner()
}

pub const DOCX_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
pub const XLSX_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";

pub fn docx_with(extra: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut parts = vec![("word/document.xml", DOCUMENT_XML.as_bytes().to_vec())];
    parts.extend(extra.iter().cloned());
    office_zip(DOCX_TYPE, &parts)
}

pub fn zip_entry(zip_bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).ok()?;
    let mut f = z.by_name(name).ok()?;
    let mut v = Vec::new();
    f.read_to_end(&mut v).ok()?;
    Some(v)
}

/// EXIF whose IFD0 claims more entries than the blob holds: kamadak-exif refuses it.
pub fn broken_exif() -> Vec<u8> {
    let mut b = phone_exif();
    b[8] = 0x00;
    b[9] = 0x40; // 64 entries in IFD0
    b.truncate(60);
    b
}
