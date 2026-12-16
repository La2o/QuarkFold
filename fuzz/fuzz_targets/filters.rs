#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| quarkfold_fuzz::check_filters(data));
