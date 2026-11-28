//! XMP packets: a one-line summary of who made the file, for reporting.

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = s.find(start)? + start.len();
    let j = s[i..].find(end)?;
    Some(s[i..i + j].trim()).filter(|v| !v.is_empty())
}

/// The first `dc:creator` entry, else `xmp:CreatorTool`, else "present".
pub(crate) fn summary(xml: &str) -> String {
    xml.find("dc:creator")
        .and_then(|i| between(&xml[i..], "<rdf:li>", "</rdf:li>"))
        .or_else(|| between(xml, "<xmp:CreatorTool>", "</xmp:CreatorTool>"))
        .or_else(|| between(xml, "xmp:CreatorTool=\"", "\""))
        .unwrap_or("present")
        .to_string()
}
