//! Stable-Rust stand-in for the fuzzers: seeded random damage to every fixture must never panic,
//! and anything that cleans must rescan with nothing left.
mod common;
use common::*;
use privaclean_core::{bmff, jpeg, office, pdf, png, webp, Format, Scan};

type Pair = (fn(&[u8]) -> privaclean_core::Result<Scan>, fn(&[u8]) -> privaclean_core::Result<Vec<u8>>);

fn docx_scan(b: &[u8]) -> privaclean_core::Result<Scan> {
    office::scan(b, Format::Docx)
}
fn docx_clean(b: &[u8]) -> privaclean_core::Result<Vec<u8>> {
    office::clean(b, Format::Docx)
}

fn media(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/fixtures/media/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

pub fn fixtures() -> Vec<(&'static str, Vec<u8>, Pair)> {
    let docx = docx_with(&[
        ("docProps/core.xml", CORE_XML.into()),
        ("docProps/app.xml", APP_XML.into()),
        ("word/media/image1.jpeg", jpeg_with(&[(0xE1, app1(&phone_exif()))])),
    ]);
    vec![
        (
            "jpeg",
            jpeg_with(&[(0xE1, app1(&phone_exif())), (0xE1, xmp_packet("Efe")), (0xFE, b"c".to_vec())]),
            (jpeg::scan, jpeg::clean),
        ),
        (
            "png",
            png_with(&[png_chunk(b"tEXt", b"Author\0Efe"), png_chunk(b"eXIf", &phone_exif())]),
            (png::scan, png::clean),
        ),
        ("webp", webp_extended(Some(&phone_exif()), Some(b"<x/>"), None), (webp::scan, webp::clean)),
        (
            "pdf",
            std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/sample.pdf")).unwrap(),
            (pdf::scan, pdf::clean),
        ),
        ("office", docx, (docx_scan, docx_clean)),
        ("heic", media("photo.heic"), (bmff::scan, bmff::clean)),
        ("mov", media("clip.mov"), (bmff::scan, bmff::clean)),
    ]
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn damaged_inputs_never_panic() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for (name, base, (scan, clean)) in fixtures() {
        for i in 0..400 {
            let mut d = base.clone();
            match rng.next() % 3 {
                0 => {
                    for _ in 0..1 + rng.next() % 8 {
                        let at = (rng.next() as usize) % d.len();
                        d[at] = rng.next() as u8;
                    }
                }
                1 => d.truncate((rng.next() as usize) % d.len()),
                _ => {
                    let at = (rng.next() as usize) % d.len();
                    let n = (rng.next() as usize) % 64;
                    d.splice(at..at, std::iter::repeat_n(rng.next() as u8, n));
                }
            }
            let _ = scan(&d);
            if let Ok(c) = clean(&d) {
                if let Ok(s) = scan(&c) {
                    assert!(s.fields.is_empty(), "{name} mutation {i}: left {:?}", s.fields);
                }
            }
        }
    }
}

/// Writes the fixtures to fuzz/seeds/<target>/ for cargo-fuzz. Run with --ignored after changes.
#[test]
#[ignore = "writes files"]
fn write_fuzz_seeds() {
    for (name, data, _) in fixtures() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("seed"), data).unwrap();
    }
}
