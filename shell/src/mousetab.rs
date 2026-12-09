// Настройки → устройства → мышь и тачпад: скорость и ускорение указателя, у тачпада ещё касание вместо щелчка и прокрутка «как на телефоне».
// Раньше настроек ввода в Neri не было совсем: мышь стояла «плоской» на скорости по умолчанию, тачпад — на значениях libinput, и поменять это можно
// было только правкой конфига niri. Значения пишутся в input.kdl (niricfg::input_kdl) и применяются сразу, niri перечитывает файл сам.

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::settings::title;
use crate::ui::{Act, Ui};

/// подпись ползунка скорости: «0» — как задано системой, иначе со знаком
fn speed_text(v: f32) -> String {
    if v.abs() < 0.05 { "0".into() } else { format!("{v:+.1}") }
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let x2 = b.x + half + 20;
    let mut y = title(ui, b.x, b.y, b.w, "мышь");
    ui.slider(R::new(b.x, y, b.w, 40), "скорость указателя", (s.mouse_speed + 1.0) / 2.0, &speed_text(s.mouse_speed), 20, Act::SSlider("mouse_speed", 0.0, 1.0, 20));
    y += 50;
    ui.toggle(R::new(b.x, y, b.w, 40), "ускорение указателя", "выключено: указатель движется ровно, как рука", s.mouse_accel, Act::SBool("mouse_accel"));
    y += 54;
    y = title(ui, b.x, y, b.w, "тачпад");
    ui.slider(R::new(b.x, y, b.w, 40), "скорость указателя", (s.touchpad_speed + 1.0) / 2.0, &speed_text(s.touchpad_speed), 20, Act::SSlider("touchpad_speed", 0.0, 1.0, 20));
    y += 50;
    ui.toggle(R::new(b.x, y, half, 40), "ускорение указателя", "быстрее рука — дальше путь", s.touchpad_accel, Act::SBool("touchpad_accel"));
    ui.toggle(R::new(x2, y, half, 40), "касание — щелчок", "коснуться вместо нажатия", s.touchpad_tap, Act::SBool("touchpad_tap"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "прокрутка как на телефоне", "пальцы вниз — страница вниз", s.touchpad_natural, Act::SBool("touchpad_natural"));
    y += 54;
    ui.wrap(PX, R::new(b.x, y, b.w, 60), "если указатель в каком-то окне кажется слишком быстрым или медленным, начни со скорости: это значение для всей системы, а не для одной программы", t.text_faint, 3);
}
