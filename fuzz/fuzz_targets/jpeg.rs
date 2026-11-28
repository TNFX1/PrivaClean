#![no_main]
use libfuzzer_sys::fuzz_target;
use privaclean_core::jpeg;

// Never panic; and whatever cleans must rescan clean.
fuzz_target!(|data: &[u8]| {
    if jpeg::scan(data).is_ok() {
        if let Ok(cleaned) = jpeg::clean(data) {
            if let Ok(s) = jpeg::scan(&cleaned) {
                assert!(s.fields.is_empty(), "left after clean: {:?}", s.fields);
            }
        }
    }
});
