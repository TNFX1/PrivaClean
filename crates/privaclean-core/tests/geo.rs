use privaclean_core::geo::nearest_place;

#[test]
fn istanbul() {
    assert_eq!(nearest_place(41.0082, 28.9784).as_deref(), Some("Istanbul, TR"));
}

#[test]
fn ankara() {
    assert_eq!(nearest_place(39.9334, 32.8597).as_deref(), Some("Ankara, TR"));
}

#[test]
fn open_ocean_is_none() {
    assert_eq!(nearest_place(0.0, -160.0), None);
}
