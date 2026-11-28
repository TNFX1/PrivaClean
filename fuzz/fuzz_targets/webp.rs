#![no_main]
use libfuzzer_sys::fuzz_target;
use privaclean_core::webp;

// Never panic; and whatever cleans must rescan clean.
fuzz_target!(|data: &[u8]| {
    if webp::scan(data).is_ok() {
        if let Ok(cleaned) = webp::clean(data) {
            if let Ok(s) = webp::scan(&cleaned) {
                assert!(s.fields.is_empty(), "left after clean: {:?}", s.fields);
            }
        }
    }
});
