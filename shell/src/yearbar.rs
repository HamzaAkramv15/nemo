// Виджет «год»: сколько года прошло. Ничего не опрашивает, меняется раз в сутки. Классический — год, проценты и полоса из 52 клеток (недели);
// японский — год по эре Рэйва и двенадцать клеток-месяцев со знаками 一…十二 (прошедшие залиты, текущий — акцентом).

use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{C, R};
use crate::ui::Ui;

pub const DESIGNS: &[(&str, &str)] = &[("", "классический"), ("washi", "японский")];

/// номер дня в году, дней в году и доля прошедшего (день считается прошедшим наполовину: в полдень ровно середина)
pub fn progress(year: i32, mon: u32, day: u32) -> (i64, i64, f64) {
    let first = crate::widgets::days_from_civil(year, 1, 1);
    let n = crate::widgets::days_from_civil(year, mon, day) - first + 1;
    let total = crate::widgets::days_from_civil(year + 1, 1, 1) - first;
    (n, total, n as f64 / total as f64)
}

/// образец для картинок (`shot`): дата задана
static MOCK: std::sync::Mutex<Option<(i32, u32, u32)>> = std::sync::Mutex::new(None);

pub fn set_mock(v: Option<(i32, u32, u32)>) {
    if let Ok(mut m) = MOCK.lock() {
        *m = v;
    }
}

pub(crate) fn draw(ui: &mut Ui, st: &crate::app::State, w: &Widget, r: R, c: C) {
    crate::widgets::panel(ui, st, w, r);
    let t = ui.t;
    let (year, mon, day) = MOCK.lock().ok().and_then(|m| *m).unwrap_or_else(|| {
        let tm = crate::clock::local_now();
        (tm.year, tm.mon, tm.day)
    });
    let (n, total, frac) = progress(year, mon, day);
    let pad = if w.frame { 14 } else { 4 };
    let pct = format!("{:.0}%", frac * 100.0);
    if w.design == "washi" {
        let jf = font::jp(16);
        let era = crate::clockdesign::reiwa(year);
        let eh = format!("{} {}月", if era.is_empty() { year.to_string() } else { era }, crate::clockdesign::kanji_num(mon));
        ui.text(jf, pad, pad, &eh, c);
        let big = font::px(if w.size == "s" { 32 } else { 48 });
        let pw = ui.text(big, pad, pad + 22, &pct, t.text_hi);
        ui.text(PX, pad + pw + 10, pad + 22 + ui.f.line(big) - 22, &format!("{n}/{total}"), t.text_dim);
        // двенадцать месяцев: 一…十二 в клетках
        let cell = ((r.w - 2 * pad) / 12).min(26);
        let y = r.h - pad - cell;
        for m in 1..=12u32 {
            let x = pad + (m as i32 - 1) * cell;
            let rr = R::new(x + 1, y, cell - 2, cell - 2);
            let (fill, fg) = if m == mon { (c, t.on_accent) } else if m < mon { (t.border.alpha(0.8), t.text_dim) } else { (t.surface.alpha(0.5), t.text_faint) };
            ui.cv.fill(rr, fill);
            // цифрами: двузначные месяцы (11, 12) одним знаком 十 не записать, а «一» и «二» спутались бы с январём и февралём
            let one = m.to_string();
            let ow = ui.f.width(PX, &one);
            ui.text(PX, rr.x + (rr.w - ow) / 2, rr.y + (rr.h - 18) / 2, &one, fg);
        }
    } else {
        let big = font::px(if w.size == "s" { 32 } else { 48 });
        let yw = ui.text(big, pad, pad - 2, &year.to_string(), t.text_hi);
        ui.text_right(big, R::new(pad + yw, pad - 2, r.w - 2 * pad - yw, ui.f.line(big)), &pct, c);
        ui.text(PX, pad, pad + ui.f.line(big) + 2, &format!("{n} / {total}"), t.text_dim);
        // 52 клетки — недели
        let cells = 52;
        let cw = ((r.w - 2 * pad) / cells).max(2);
        let used = (frac * cells as f64).round() as i32;
        let y = r.h - pad - 10;
        for i in 0..cells {
            ui.cv.fill(R::new(pad + i * cw, y, cw - 1, 8), if i < used { c } else { t.border.alpha(0.6) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_of_known_days() {
        assert_eq!(progress(2026, 1, 1).0, 1);
        assert_eq!(progress(2026, 12, 31), (365, 365, 1.0));
        assert_eq!(progress(2024, 12, 31).0, 366);
        let (n, total, f) = progress(2026, 7, 2);
        assert_eq!((n, total), (183, 365));
        assert!((f - 0.5014).abs() < 0.001);
    }
}
