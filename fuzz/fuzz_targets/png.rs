#![no_main]
use libfuzzer_sys::fuzz_target;
use privaclean_core::png;

// Never panic; and whatever cleans must rescan clean.
fuzz_target!(|data: &[u8]| {
    if png::scan(data).is_ok() {
        if let Ok(cleaned) = png::clean(data) {
            if let Ok(s) = png::scan(&cleaned) {
                assert!(s.fields.is_empty(), "left after clean: {:?}", s.fields);
            }
        }
    }
});
