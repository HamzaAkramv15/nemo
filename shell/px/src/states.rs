// What a screen says when there is nothing to show, when it is waiting, and when something failed: an icon, a sentence, a hint of what to do,
// and when there is an action, a button for it (project rule 1: never fail silently). One layout for all of them so every empty page looks
// like it belongs to the same desktop. The texts are the caller's (and already translated by `Ui::tr` when drawn through `ui.text_*`).

use crate::gfx::R;
use crate::ui::{Action, Cur, Tone, Ui};

/// the standard state: a large icon, a sentence, a hint; with `action` a button under them. `r` is the area it is centred in.
pub fn empty_state<A: Action>(ui: &mut Ui<A>, r: R, icon: &str, line: &str, hint: &str, action: Option<(&str, A)>) {
    let t = ui.t;
    let y = r.y + 40;
    ui.cv.icon(icon, r.x + r.w / 2 - 14, y, 4, t.text_faint);
    ui.text_center(crate::font::PX, R::new(r.x, y + 44, r.w, 24), line, t.text_dim);
    if !hint.is_empty() {
        ui.text_center(crate::font::PX, R::new(r.x, y + 70, r.w, 24), hint, t.text_faint);
    }
    if let Some((label, act)) = action {
        let bw = (ui.w(crate::font::PX, label) + 40).max(120);
        ui.button(R::new(r.x + (r.w - bw) / 2, y + 104, bw, 26), label, "", Tone::Plain, false, true, act);
    }
}

/// the quiet variant for a list that is empty or found nothing: a line and a hint, no icon (used where the list is small and an icon would
/// dominate), the first line at `y + 20`, the second at `y + 46`
pub fn empty_lines<A: Action>(ui: &mut Ui<A>, r: R, line: &str, hint: Option<&str>) {
    let t = ui.t;
    ui.text_center(crate::font::PX, R::new(r.x, r.y + 20, r.w, 20), line, t.text_faint);
    if let Some(h) = hint {
        ui.text_center(crate::font::PX, R::new(r.x, r.y + 46, r.w, 20), h, t.text_faint);
    }
}

/// waiting for something: a sentence and a row of dots that moves (asks the caller's loop for another frame while it is drawn)
pub fn loading_state<A: Action>(ui: &mut Ui<A>, r: R, line: &str) {
    let t = ui.t;
    ui.text_center(crate::font::PX, R::new(r.x, r.y + 40, r.w, 24), line, t.text_dim);
    // a picture (NERI_FROZEN_NOW) holds the dots still so it is the same every time
    let phase = if std::env::var_os("NERI_FROZEN_NOW").is_some() { 1 } else { (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0) / 300 % 3) as i32 };
    for i in 0..3 {
        let c = if i == phase { t.red } else { t.border };
        ui.cv.fill(R::new(r.x + r.w / 2 - 14 + i * 12, r.y + 72, 6, 6), c);
    }
    ui.anim = true;
}

/// something failed: what happened, why when it is known, what to do; with `action` a button. The icon and the colour say it is an error.
pub fn error_state<A: Action>(ui: &mut Ui<A>, r: R, what: &str, why: &str, fix: &str, action: Option<(&str, A)>) {
    let t = ui.t;
    let y = r.y + 30;
    ui.cv.icon("close", r.x + r.w / 2 - 14, y, 4, t.red);
    ui.text_center(crate::font::PX, R::new(r.x, y + 44, r.w, 24), what, t.text);
    let mut yy = y + 70;
    if !why.is_empty() {
        yy += ui.wrap(crate::font::PX, R::new(r.x + 20, yy, r.w - 40, 60), why, t.text_dim, 3) + 4;
    }
    if !fix.is_empty() {
        ui.text_center(crate::font::PX, R::new(r.x, yy, r.w, 24), fix, t.text_faint);
        yy += 28;
    }
    if let Some((label, act)) = action {
        let bw = (ui.w(crate::font::PX, label) + 40).max(120);
        ui.button(R::new(r.x + (r.w - bw) / 2, yy + 6, bw, 26), label, "", Tone::Primary, false, true, act);
    }
    let _ = Cur::Default;
}
