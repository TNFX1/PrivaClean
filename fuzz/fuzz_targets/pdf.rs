#![no_main]
use libfuzzer_sys::fuzz_target;
use privaclean_core::pdf;

// Never panic; and whatever cleans must rescan clean.
fuzz_target!(|data: &[u8]| {
    if pdf::scan(data).is_ok() {
        if let Ok(cleaned) = pdf::clean(data) {
            if let Ok(s) = pdf::scan(&cleaned) {
                assert!(s.fields.is_empty(), "left after clean: {:?}", s.fields);
            }
        }
    }
});
