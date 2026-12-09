// Страница «изменённое» (S4): всё, что отличается от заводских настроек, одним списком — ключ, значение, «вернуть» у каждой.
// Правый щелчок по строке настроек и «сбросить страницу» в шапке остаются; здесь видно всё сразу.
// i18n: tf! (ru, en, pt)

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::ui::{Act, Tone, Ui};

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let mut y = crate::settings::title(ui, b.x, b.y, b.w, "изменённое — что отличается от заводского");
    let list = st.set.changed_pairs();
    if list.is_empty() {
        ui.text_center(PX, R::new(b.x, y + 40, b.w, 20), "всё как с завода", t.text_faint);
        return;
    }
    let line = crate::tf!("отличается от заводских: {}", "differs from the factory settings: {}", "diferem das de fábrica: {}", list.len());
    ui.text_in(PX, R::new(b.x, y, b.w, 20), &line, t.text_dim);
    y += 28;
    let bw = 30;
    for (k, v) in &list {
        let r = R::new(b.x, y, b.w, 26);
        let hov = ui.hover(r);
        if hov {
            ui.cv.fill(r, t.surface_hi.alpha(0.5));
        }
        let kw = (b.w * 2 / 5).min(260);
        ui.text_in(PX, R::new(b.x + 6, y + 3, kw, 20), k, t.text);
        let vtxt = ui.f.elide(PX, v, b.w - kw - bw - 24);
        ui.text_in(PX, R::new(b.x + kw + 12, y + 3, b.w - kw - bw - 20, 20), &vtxt, t.text_faint);
        ui.button(R::new(b.right() - bw, y + 1, bw, 24), "", "reboot", Tone::Ghost, false, true, Act::SResetKey(k.clone()));
        y += 28;
    }
}
