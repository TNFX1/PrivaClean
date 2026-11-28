//! Office Open XML (docx, xlsx, pptx): clear the document properties, drop custom properties,
//! clean embedded photos, and copy every other part byte-for-byte.

use crate::model::{Category, Error, Field, Format, Result, Scan, Warning};
use quick_xml::events::Event;
use quick_xml::{Reader, Writer};
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const CFB: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const ENTRY_LIMIT: u64 = 1 << 30;
const TOTAL_LIMIT: u64 = 1 << 30;
const MAX_RATIO: u64 = 200;

const CORE: &str = "docProps/core.xml";
const APP: &str = "docProps/app.xml";
const CUSTOM: &str = "docProps/custom.xml";
const WORKBOOK: &str = "xl/workbook.xml";

/// core.xml local names → (category, key). All of them are removed by `clean`.
const CORE_FIELDS: &[(&str, Category, &str)] = &[
    ("creator", Category::People, "author"),
    ("lastModifiedBy", Category::People, "last_modified_by"),
    ("created", Category::Time, "created"),
    ("modified", Category::Time, "modified"),
    ("lastPrinted", Category::Time, "last_printed"),
    ("revision", Category::Other, "revision"),
    ("title", Category::Other, "title"),
    ("subject", Category::Other, "subject"),
    ("keywords", Category::Other, "keywords"),
    ("description", Category::Other, "description"),
    ("category", Category::Other, "category"),
    ("contentStatus", Category::Other, "content_status"),
    ("identifier", Category::Other, "identifier"),
];

const APP_FIELDS: &[(&str, Category, &str)] = &[
    ("Company", Category::People, "company"),
    ("Manager", Category::People, "manager"),
    ("TotalTime", Category::Other, "editing_minutes"),
    ("Template", Category::Other, "template"),
    ("HyperlinkBase", Category::Other, "hyperlink_base"),
];

struct Entry {
    name: String,
    data: Vec<u8>,
}

/// Reads every entry within the size limits (declared sizes are checked before reading).
fn read_all(bytes: &[u8]) -> Result<Vec<Entry>> {
    if bytes.starts_with(CFB) {
        return Err(Error::Locked); // password-protected Office files are CFB containers
    }
    let mut z = ZipArchive::new(Cursor::new(bytes)).map_err(|e| Error::Malformed(format!("Office: {e}")))?;
    let mut total = 0u64;
    let mut out = Vec::with_capacity(z.len());
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| Error::Malformed(format!("Office: {e}")))?;
        let (size, packed) = (f.size(), f.compressed_size().max(1));
        total = total.saturating_add(size);
        if size > ENTRY_LIMIT || total > TOTAL_LIMIT || (size > 1 << 20 && size / packed > MAX_RATIO) {
            return Err(Error::TooLarge);
        }
        let name = f.name().map_err(|e| Error::Malformed(format!("Office: {e}")))?.into_owned();
        let mut data = Vec::with_capacity(size as usize);
        f.take(size + 1).read_to_end(&mut data).map_err(|e| Error::Malformed(format!("Office: {e}")))?;
        if data.len() as u64 > size {
            return Err(Error::Malformed(format!("Office: {name} is larger than declared")));
        }
        out.push(Entry { name, data });
    }
    Ok(out)
}

/// Text of each element whose local name is in `table`.
fn xml_fields(xml: &[u8], table: &[(&str, Category, &str)], out: &mut Vec<Field>) {
    let mut r = Reader::from_reader(xml);
    let mut current: Option<(Category, &str)> = None;
    let mut buf = Vec::new();
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                current = table.iter().find(|(n, _, _)| *n == e.local_name().as_ref()).map(|(_, c, k)| (*c, *k))
            }
            Ok(Event::Text(t)) => {
                if let Some((cat, key)) = current {
                    let raw = t.html_content();
                    let v = quick_xml::escape::unescape(&raw)
                        .map(|s| s.trim().to_string())
                        .unwrap_or_else(|_| raw.trim().to_string());
                    if !v.is_empty() {
                        let v = match (cat, v.get(..10), v.get(11..16)) {
                            (Category::Time, Some(date), Some(time)) if v.as_bytes()[10] == b'T' => {
                                format!("{date} {time}")
                            }
                            _ => v,
                        };
                        out.push(Field::new(cat, key, v));
                    }
                }
            }
            Ok(Event::End(_)) => current = None,
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
}

/// The same XML without the elements whose local names are in `names`, and without empty
/// elements that have `attr` equal to one of `values` (used for content types and rels).
fn xml_without(xml: &[u8], names: &[&str], attr: &str, values: &[&str]) -> Result<Vec<u8>> {
    let mut r = Reader::from_reader(xml);
    let mut w = Writer::new(Vec::new());
    let mut skip = 0usize;
    let mut buf = Vec::new();
    let drops = |e: &quick_xml::events::BytesStart| {
        names.iter().any(|n| *n == e.local_name().as_ref())
            || e.attributes().flatten().any(|a| a.key.as_ref() == attr && values.iter().any(|v| *v == a.value.as_ref()))
    };
    loop {
        let ev = r.read_event_into(&mut buf).map_err(|e| Error::Malformed(format!("Office XML: {e}")))?;
        match &ev {
            Event::Eof => break,
            Event::Start(e) if skip > 0 || drops(e) => skip += 1,
            Event::End(_) if skip > 0 => skip -= 1,
            Event::Empty(e) if skip > 0 || drops(e) => {}
            _ if skip > 0 => {}
            _ => w.write_event(ev.borrow()).map_err(|e| Error::Malformed(format!("Office XML: {e}")))?,
        }
        buf.clear();
    }
    Ok(w.into_inner())
}

/// The `attr` value of every element whose local name is `name`.
fn xml_attr_fields(xml: &[u8], name: &str, attr: &str, cat: Category, key: &str, out: &mut Vec<Field>) {
    let mut r = Reader::from_reader(xml);
    let mut buf = Vec::new();
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.local_name().as_ref() == name => {
                for a in e.attributes().flatten().filter(|a| a.key.as_ref() == attr) {
                    out.push(Field::new(cat, key, a.value.as_ref().to_string()));
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
}

fn is_media_image(name: &str) -> bool {
    name.contains("/media/")
}

fn basename(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

fn image_scan(data: &[u8]) -> Option<Scan> {
    match crate::detect(data) {
        Format::Jpeg => crate::jpeg::scan(data).ok(),
        Format::Png => crate::png::scan(data).ok(),
        Format::Webp => crate::webp::scan(data).ok(),
        _ => None,
    }
}

fn image_clean(data: &[u8]) -> Option<Vec<u8>> {
    match crate::detect(data) {
        Format::Jpeg => crate::jpeg::clean(data).ok(),
        Format::Png => crate::png::clean(data).ok(),
        Format::Webp => crate::webp::clean(data).ok(),
        _ => None,
    }
}

pub fn scan(bytes: &[u8], _format: Format) -> Result<Scan> {
    let mut s = Scan::default();
    for e in read_all(bytes)? {
        let n = e.name.as_str();
        match n {
            CORE => xml_fields(&e.data, CORE_FIELDS, &mut s.fields),
            APP => xml_fields(&e.data, APP_FIELDS, &mut s.fields),
            WORKBOOK => xml_attr_fields(&e.data, "absPath", "url", Category::People, "file_path", &mut s.fields),
            CUSTOM => {
                let count = e.data.windows(9).filter(|w| w == b"<property").count();
                s.fields.push(Field::new(Category::Other, "custom_properties", count.to_string()));
            }
            _ if is_media_image(n) => {
                if let Some(img) = image_scan(&e.data) {
                    s.fields.extend(
                        img.fields
                            .into_iter()
                            .map(|f| Field::new(f.category, format!("{}: {}", basename(n), f.key), f.value)),
                    );
                }
            }
            _ => {}
        }
        let contains = |needle: &[u8]| e.data.windows(needle.len()).any(|w| w == needle);
        // word/comments.xml, xl/comments1.xml, ppt/comments/comment1.xml, threaded comments, and the
        // parts that list comment authors (word/people.xml, ppt/commentAuthors.xml, ppt/authors.xml)
        let comment_part = n.ends_with(".xml")
            && (basename(n).starts_with("comment")
                || n.contains("/comments/")
                || n.contains("threadedComments")
                || basename(n).ends_with("uthors.xml")
                || n == "word/people.xml");
        if comment_part && !s.warnings.contains(&Warning::OfficeComments) {
            s.warnings.push(Warning::OfficeComments);
        }
        if n == "word/document.xml" && (contains(b"<w:ins ") || contains(b"<w:del ")) {
            s.warnings.push(Warning::TrackedChanges);
        }
        if n == "xl/workbook.xml" && (contains(b"state=\"hidden\"") || contains(b"state=\"veryHidden\"")) {
            s.warnings.push(Warning::HiddenSheets);
        }
    }
    Ok(s)
}

pub fn clean(bytes: &[u8], _format: Format) -> Result<Vec<u8>> {
    let entries = read_all(bytes)?;
    let mut src = ZipArchive::new(Cursor::new(bytes)).map_err(|e| Error::Malformed(format!("Office: {e}")))?;
    let core_names: Vec<&str> = CORE_FIELDS.iter().map(|(n, _, _)| *n).collect();
    let app_names: Vec<&str> = APP_FIELDS.iter().map(|(n, _, _)| *n).collect();
    let custom_refs = ["/docProps/custom.xml", "docProps/custom.xml"];
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for (i, e) in entries.iter().enumerate() {
        let n = e.name.as_str();
        let new = match n {
            CUSTOM => continue,
            CORE => Some(xml_without(&e.data, &core_names, "", &[])?),
            APP => Some(xml_without(&e.data, &app_names, "", &[])?),
            // Excel's save folder (holds the Windows user name); carries no content
            WORKBOOK => Some(xml_without(&e.data, &["absPath"], "", &[])?),
            "[Content_Types].xml" => Some(xml_without(&e.data, &[], "PartName", &custom_refs)?),
            _ if n.ends_with(".rels") => Some(xml_without(&e.data, &[], "Target", &custom_refs)?),
            _ if is_media_image(n) => image_clean(&e.data),
            _ => None,
        };
        let raw = src.by_index_raw(i).map_err(|e| Error::Malformed(format!("Office: {e}")))?;
        let zerr = |e: zip::result::ZipError| Error::Malformed(format!("Office: {e}"));
        match new {
            // untouched parts keep their exact compressed bytes
            None => out.raw_copy_file(raw).map_err(zerr)?,
            Some(data) => {
                let opts = SimpleFileOptions::default().compression_method(raw.compression());
                drop(raw);
                out.start_file(n, opts).map_err(zerr)?;
                out.write_all(&data)?;
            }
        }
    }
    Ok(out.finish().map_err(|e| Error::Malformed(format!("Office: {e}")))?.into_inner())
}
