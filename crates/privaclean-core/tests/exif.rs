mod common;
use privaclean_core::exif::{exif_fields, minimal_exif, orientation};
use privaclean_core::{Category, Error, Field};

fn has(fields: &[Field], cat: Category, key: &str, value: &str) -> bool {
    fields.iter().any(|f| f.category == cat && f.key == key && f.value == value)
}

#[test]
fn fields_by_category() {
    let f = exif_fields(&common::phone_exif()).unwrap();
    assert!(has(&f, Category::Device, "camera_make", "Apple"), "{f:?}");
    assert!(has(&f, Category::Device, "camera_model", "iPhone 15 Pro"), "{f:?}");
    assert!(has(&f, Category::Time, "taken", "2026-11-12 21:43"), "{f:?}");
    assert!(has(&f, Category::Location, "gps", "41.0082, 28.9784"), "{f:?}");
    assert!(has(&f, Category::Location, "gps_altitude", "12.5 m"), "{f:?}");
    assert!(!f.iter().any(|x| x.key.contains("Orientation")), "orientation is not personal: {f:?}");
}

#[test]
fn southern_western_gps_is_negative() {
    let blob = common::exif_blob("X", "Y", "2026:01:01 00:00:00", Some((-33.8688, -70.6693)), 1);
    let f = exif_fields(&blob).unwrap();
    assert!(has(&f, Category::Location, "gps", "-33.8688, -70.6693"), "{f:?}");
}

#[test]
fn orientation_read() {
    assert_eq!(orientation(&common::phone_exif()), Some(6));
}

#[test]
fn minimal_roundtrip() {
    let m = minimal_exif(6);
    assert!(exif_fields(&m).unwrap().is_empty());
    assert_eq!(orientation(&m), Some(6));
}

#[test]
fn garbage_is_error() {
    assert!(matches!(exif_fields(b"nope"), Err(Error::Malformed(_))));
}

#[test]
fn gps_gets_nearest_place() {
    let f = exif_fields(&common::phone_exif()).unwrap();
    assert!(has(&f, Category::Location, "place", "Istanbul, TR"), "{f:?}");
}

#[test]
fn non_ascii_time_does_not_panic() {
    let blob = common::exif_blob("A", "B", "2026:11:12 21:4ş0", None, 1);
    assert!(exif_fields(&blob).unwrap().iter().any(|f| f.key == "taken"));
}
