// A key hint: a small key cap and what it does («Enter  open»). Drawn the same way on every page that has keyboard shortcuts, so a person
// learns to read them once. `hints` draws a row of them from the left and returns the x where it ended.

use crate::gfx::{BoxStyle, R};
use crate::ui::{Action, Ui};

/// one hint at (x, y): the cap is as wide as the key's name needs; returns the x after the label
pub fn key_hint<A: Action>(ui: &mut Ui<A>, x: i32, y: i32, key: &str, label: &str) -> i32 {
    let t = ui.t;
    let kw = (ui.w(crate::font::PX, key) + 12).max(22);
    ui.cv.pxbox(R::new(x, y, kw, 20), &BoxStyle::new(t.code_bg, t.border));
    ui.text_center(crate::font::PX, R::new(x, y, kw, 20), key, t.text_dim);
    let lw = ui.w(crate::font::PX, label);
    ui.text_in(crate::font::PX, R::new(x + kw + 6, y, lw + 4, 20), label, t.text_faint);
    x + kw + 6 + lw + 16
}

/// a row of hints, left to right; stops before it would run past `x_max`
pub fn hints<A: Action>(ui: &mut Ui<A>, x: i32, y: i32, x_max: i32, items: &[(&str, &str)]) -> i32 {
    let mut cx = x;
    for (k, l) in items {
        let need = ui.w(crate::font::PX, k).max(10) + 12 + 6 + ui.w(crate::font::PX, l) + 16;
        if cx + need > x_max {
            break;
        }
        cx = key_hint(ui, cx, y, k, l);
    }
    cx
}
