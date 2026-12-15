#![no_main]
use libfuzzer_sys::fuzz_target;
use privaclean_core::bmff;

// Never panic; and whatever cleans must rescan clean.
fuzz_target!(|data: &[u8]| {
    if bmff::scan(data).is_ok() {
        if let Ok(cleaned) = bmff::clean(data) {
            if let Ok(s) = bmff::scan(&cleaned) {
                assert!(s.fields.is_empty(), "left after clean: {:?}", s.fields);
            }
        }
    }
});
