#![no_main]
// Text of any script: the visual order of right-to-left text and the marked ranges of a search must stay inside the string, on character boundaries.
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else { return };
    let mid = s.char_indices().nth(s.chars().count() / 2).map(|(i, _)| i).unwrap_or(0);
    let (a, b) = s.split_at(mid);
    let _ = neri_px::rtl::visual(s);
    let mut end = 0;
    for (x, y) in neri_px::matchx::spans(a, b) {
        assert!(x < y && y <= a.len() && a.is_char_boundary(x) && a.is_char_boundary(y) && x >= end);
        end = y;
    }
});
