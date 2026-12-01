#![no_main]
// .desktop and icon-theme files of any content are read without a panic.
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        for (name, kv) in nemo_px::icons::parse_ini(s) {
            let _ = (name, kv);
        }
    }
});
