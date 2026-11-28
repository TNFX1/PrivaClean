#![no_main]
use libfuzzer_sys::fuzz_target;
use privaclean_core::{office, Format};

// Never panic; and whatever cleans must rescan clean.
fuzz_target!(|data: &[u8]| {
    if office::scan(data, Format::Docx).is_ok() {
        if let Ok(cleaned) = office::clean(data, Format::Docx) {
            if let Ok(s) = office::scan(&cleaned, Format::Docx) {
                assert!(s.fields.is_empty(), "left after clean: {:?}", s.fields);
            }
        }
    }
});
