#![no_main]
// A style file (style.json) of any content gives a look, never a panic: a wrong value falls back to the default.
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(data) {
        let _ = nemo_px::look::Look::from_json(&v, None);
        let _ = nemo_px::look::Look::from_json(&v, Some(true));
    }
});
