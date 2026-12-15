//! HEIC/AVIF photos and MP4/MOV videos. The fixtures are small real files made with libheif's
//! heif-enc (from a JPEG with iPhone EXIF + GPS) and ffmpeg (location, make, model, creation time).
//! Cleaning must leave nothing, keep the length, and change no byte outside the metadata it reports.
use privaclean_core::{bmff, clean, default_dest, scan, Format, Warning};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/fixtures/media/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn fields(b: &[u8]) -> Vec<String> {
    bmff::scan(b).unwrap().fields.iter().map(|f| format!("{}={}", f.key, f.value)).collect()
}

/// Every changed byte lies inside one of the plan's patches.
fn only_patched(before: &[u8]) {
    let plan = bmff::plan(&mut std::io::Cursor::new(before), before.len() as u64).unwrap();
    let after = bmff::clean(before).unwrap();
    assert_eq!(after.len(), before.len());
    for (i, (a, b)) in before.iter().zip(&after).enumerate() {
        if a != b {
            assert!(
                plan.patches.iter().any(|p| (p.at as usize..p.at as usize + p.bytes.len()).contains(&i)),
                "byte {i} changed outside a patch"
            );
        }
    }
}

#[test]
fn heic_and_avif_exif_items() {
    for n in ["photo.heic", "photo.avif"] {
        let b = fixture(n);
        let f = fields(&b);
        for want in ["camera_make=Apple", "camera_model=iPhone 15 Pro", "gps=40.9900, 29.0300", "place=Istanbul, TR"] {
            assert!(f.iter().any(|x| x == want), "{n}: {want} missing in {f:?}");
        }
        assert_eq!(fields(&bmff::clean(&b).unwrap()), Vec::<String>::new(), "{n}");
        only_patched(&b);
    }
}

#[test]
fn mp4_location_box_and_times() {
    let b = fixture("clip.mp4");
    let f = fields(&b);
    for want in ["created=2026-11-12 21:43", "gps=40.9900, 29.0300", "software=Lavf63.16.100"] {
        assert!(f.iter().any(|x| x == want), "{want} missing in {f:?}");
    }
    assert_eq!(fields(&bmff::clean(&b).unwrap()), Vec::<String>::new());
    only_patched(&b);
}

#[test]
fn mov_keys_and_items() {
    let b = fixture("clip.mov");
    let f = fields(&b);
    for want in ["camera_make=Apple", "camera_model=iPhone 15 Pro", "gps=40.9900, 29.0300", "created=2026-11-12 21:43"]
    {
        assert!(f.iter().any(|x| x == want), "{want} missing in {f:?}");
    }
    assert_eq!(f.iter().filter(|x| x.starts_with("created=")).count(), 1, "same date reported twice: {f:?}");
    assert_eq!(fields(&bmff::clean(&b).unwrap()), Vec::<String>::new());
    only_patched(&b);
}

// ---------- hand-built boxes for what the fixtures do not cover ----------

fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    v.extend_from_slice(kind);
    v.extend_from_slice(body);
    v
}

fn ftyp(brand: &[u8; 4]) -> Vec<u8> {
    bx(b"ftyp", &[&brand[..], &[0, 0, 0, 0], &brand[..]].concat())
}

const XMP_UUID: [u8; 16] =
    [0xBE, 0x7A, 0xCF, 0xCB, 0x97, 0xA9, 0x42, 0xE8, 0x9C, 0x71, 0x99, 0x94, 0x91, 0xE3, 0xAF, 0xAC];

fn iphone_moov() -> Vec<u8> {
    // moov/meta as an iPhone writes it: QuickTime meta (no version), mdta keys, indexed ilst
    let hdlr = bx(b"hdlr", &[&[0u8; 8][..], b"mdta", &[0; 12]].concat());
    let names = ["com.apple.quicktime.location.ISO6709", "com.apple.quicktime.model", "com.apple.quicktime.software"];
    let mut keys = vec![0, 0, 0, 0];
    keys.extend_from_slice(&(names.len() as u32).to_be_bytes());
    for n in names {
        keys.extend_from_slice(&((n.len() + 8) as u32).to_be_bytes());
        keys.extend_from_slice(b"mdta");
        keys.extend_from_slice(n.as_bytes());
    }
    let mut ilst = Vec::new();
    for (i, v) in ["+41.0082+028.9784+039.000/", "iPhone 15 Pro", "18.1"].iter().enumerate() {
        let data = bx(b"data", &[&[0, 0, 0, 1, 0, 0, 0, 0][..], v.as_bytes()].concat());
        ilst.extend(bx(&((i + 1) as u32).to_be_bytes(), &data));
    }
    let meta = bx(b"meta", &[hdlr, bx(b"keys", &keys), bx(b"ilst", &ilst)].concat());
    // GoPro-style telemetry track: trak/mdia/minf/stbl/stsd with a gpmd sample entry
    let stsd = bx(b"stsd", &[&[0u8, 0, 0, 0, 0, 0, 0, 1][..], &bx(b"gpmd", &[0; 8])].concat());
    let trak = bx(b"trak", &bx(b"mdia", &bx(b"minf", &bx(b"stbl", &stsd))));
    let xmp =
        bx(b"uuid", &[&XMP_UUID[..], b"<x:xmpmeta><xmp:CreatorTool>Camera</xmp:CreatorTool></x:xmpmeta>"].concat());
    bx(b"moov", &[meta, trak, xmp].concat())
}

#[test]
fn iphone_style_moov_meta_xmp_and_gps_track() {
    let b = [ftyp(b"qt  "), iphone_moov(), bx(b"mdat", b"frames")].concat();
    let s = bmff::scan(&b).unwrap();
    let f: Vec<_> = s.fields.iter().map(|f| format!("{}={}", f.key, f.value)).collect();
    for want in ["gps=41.0082, 28.9784", "camera_model=iPhone 15 Pro", "software=18.1", "xmp=Camera"] {
        assert!(f.iter().any(|x| x == want), "{want} missing in {f:?}");
    }
    assert_eq!(s.warnings, vec![Warning::VideoGpsTrack]);
    let c = bmff::clean(&b).unwrap();
    assert_eq!(bmff::scan(&c).unwrap().fields, vec![]);
    assert!(c.ends_with(b"frames"));
    only_patched(&b);
}

#[test]
fn large_size_boxes() {
    // a 64-bit size header on udta (size field 1, then the real size)
    let xyz = [&[0u8, 18, 0, 0][..], b"+40.9900+029.0300/"].concat();
    let body = bx(&[0xA9, b'x', b'y', b'z'], &xyz);
    let mut udta = 1u32.to_be_bytes().to_vec();
    udta.extend_from_slice(b"udta");
    udta.extend_from_slice(&((body.len() + 16) as u64).to_be_bytes());
    udta.extend(body);
    let b = [ftyp(b"isom"), bx(b"moov", &udta)].concat();
    assert!(fields(&b).iter().any(|f| f == "gps=40.9900, 29.0300"));
    let c = bmff::clean(&b).unwrap();
    assert_eq!(fields(&c), Vec::<String>::new());
    assert_eq!(&c[c.len() - udta_len(&b)..][4..8], b"free");
}

fn udta_len(b: &[u8]) -> usize {
    b.len() - b.windows(4).position(|w| w == b"udta").unwrap() + 4
}

#[test]
fn no_metadata_cleans_to_same_bytes() {
    let b = [ftyp(b"isom"), bx(b"moov", &[]), bx(b"mdat", b"x")].concat();
    assert_eq!(bmff::scan(&b).unwrap().fields, vec![]);
    assert_eq!(bmff::clean(&b).unwrap(), b);
}

#[test]
fn malformed_is_an_error_not_a_panic() {
    assert!(bmff::scan(b"\0\0\0\x18ftypisom").is_err()); // size past the end
    assert!(bmff::scan(&[bx(b"moov", &[]), ftyp(b"isom")].concat()).is_err()); // ftyp not first
}

#[test]
fn path_api_streams_and_reports() {
    let dir = tempfile::tempdir().unwrap();
    for (n, format) in [("photo.heic", Format::Heic), ("photo.avif", Format::Avif), ("clip.mov", Format::Video)] {
        let src = dir.path().join(n);
        std::fs::write(&src, fixture(n)).unwrap();
        let r = scan(&src).unwrap();
        assert_eq!(r.format, format);
        assert!(!r.before.fields.is_empty());
        let dest = default_dest(&src);
        let r = clean(&src, &dest, false).unwrap();
        assert_eq!(r.after.unwrap().fields, vec![]);
        assert_eq!(std::fs::read(&dest).unwrap(), bmff::clean(&fixture(n)).unwrap());
        assert_eq!(std::fs::read(&src).unwrap(), fixture(n), "original untouched");
    }
}
