// Выбор обоев (Modal::Walls, #11): сетка миниатюр папки обоев (wallDir; пусто — ~/Pictures/Wallpapers,
// папка текущих обоев или ~/Pictures), первая клетка — пиксельные из палитры. Папку читает одна
// нить, миниатюры — другая, через общий с nemo-files кеш (nemo-px icons::thumb): сперва видимые
// строки, потом по две соседних, в памяти — не больше нескольких десятков. Щелчок ставит обои и
// возвращает в настройки, если выбор открыли оттуда; закрылся — миниатюры отпущены.

use crate::app::{App, Modal, Msg, SKind, State};
use crate::config;
use crate::font::PX;
use crate::gfx::{Img, R};
use crate::ui::{Act, Cur, Tone, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};

/// размер для `shot walls` (на деле колода — во весь экран)
pub const SIZE: (i32, i32) = (1280, 720);
const COLS: usize = 1;
/// карт по бокам от передней; рука — 2·HAND+1
const HAND: usize = 4;
const ROWS: usize = 2 * HAND + 1;
/// клетка 16:9 и зазор между клетками
const TW: i32 = 426;
const TH: i32 = 242;
const GAP: i32 = 14;
/// под картинкой карточки: полоса палитры и имя файла
const LABEL: i32 = 28;
/// откуда начинается сетка
const GX: i32 = 25;
const GY: i32 = 72;
/// больше картинок из одной папки не показываем
const MAX: usize = 500;
/// строк про запас сверху и снизу видимых
const SPARE: usize = 4;

/// очередь нити миниатюр: первая видимая строка, что уже сделано, пора ли выйти
struct Q {
    top: usize,
    have: Vec<bool>,
    stop: bool,
}

struct Worker(Arc<(Mutex<Q>, Condvar)>);

impl Drop for Worker {
    fn drop(&mut self) {
        if let Ok(mut q) = self.0 .0.lock() {
            q.stop = true;
        }
        self.0 .1.notify_all();
    }
}

/// кому достанется выбранная картинка
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    #[default]
    Desktop,
    Login,
    Both,
}

#[derive(Default)]
pub struct Walls {
    /// для: стол, вход или оба (переживает повторное открытие выбора)
    pub target: Target,
    /// номер открытия: ответы прошлого открытия выбрасываются
    pub gen: u64,
    pub dir: PathBuf,
    /// клетки: 0 — пиксельные из палитры (state/nemo/wallpaper.png), дальше картинки папки; пусто,
    /// пока нить читает папку. Тот же список у нити миниатюр
    pub tiles: Arc<[PathBuf]>,
    pub thumbs: HashMap<usize, Option<Rc<Img>>>,
    /// акцент, который дала бы картинка (DH1): считается по миниатюре, пока выбор открыт; None — серая, акцент не сменится
    pub accents: HashMap<usize, Option<u32>>,
    /// какая карточка сейчас показана на столе
    pub previewing: Option<usize>,
    /// пробел: колода отходит в сторону, видны только обои (ещё пробел или Esc — назад)
    pub peek: bool,
    /// эта карта только что поставлена: на ней и в шапке — «✓ поставлено»
    pub set_now: Option<usize>,
    /// рука скользит: на сколько карт сдвинулась передняя и когда (рисование доводит до места за SLIDE)
    pub slide: Option<(f32, std::time::Instant)>,
    /// когда колода открылась (рука поднимается снизу за RISE)
    pub opened: Option<std::time::Instant>,
    /// клетка под клавиатурой
    pub cur: usize,
    /// первая видимая строка
    pub top: usize,
    /// открыт из настроек: туда и вернуться
    pub back: bool,
    /// сколько картинок не поместилось в MAX
    pub more: usize,
    /// есть nemo-files: «папка…» и «другой файл…» спрашивают его окно выбора
    pub pick: bool,
    worker: Option<Worker>,
}

/// папка обоев: своя из настроек (wallDir), иначе Wallpapers в «Изображениях», папка текущих
/// обоев, сами «Изображения», дом. Трогает диск (сетевая папка может думать): только в нити
fn dir(wall_dir: &str, cur: Option<&Path>) -> PathBuf {
    let own = nemo_px::paths::expand(wall_dir);
    if !wall_dir.trim().is_empty() && own.is_dir() {
        return own;
    }
    let pics = Some(nemo_px::paths::pictures()).filter(|d| d.is_dir()).unwrap_or_else(|| config::home().join("Pictures"));
    if let Some(d) = ["Wallpapers", "wallpapers", "Wallpaper", "wallpaper"].iter().map(|n| pics.join(n)).find(|d| d.is_dir()) {
        return d;
    }
    if let Some(d) = cur.and_then(Path::parent).map(Path::to_path_buf).filter(|d| d.is_dir()) {
        return d;
    }
    if pics.is_dir() {
        pics
    } else {
        config::home()
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// картинки папки, которые шелл декодирует сам (без скрытых), по имени «естественно»; сколько
/// отброшено сверх MAX
fn list(dir: &Path, sort: &str) -> (Vec<PathBuf>, usize) {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| !file_name(p).starts_with('.') && crate::wall::decodable(p) && p.is_file()).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| nemo_px::paths::natural(&file_name(a), &file_name(b)));
    if sort == "new" {
        // новые первыми: время изменения файла
        let t = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        v.sort_by(|a, b| t(b).cmp(&t(a)));
    }
    let more = v.len().saturating_sub(MAX);
    v.truncate(MAX);
    (v, more)
}

/// клетки строк top.. (видимых) и по spare строк сверху и снизу
fn window(top: usize, n: usize, spare: usize) -> std::ops::Range<usize> {
    (top.saturating_sub(spare) * COLS).min(n)..((top + ROWS + spare) * COLS).min(n)
}

/// миниатюра под клетку: обрезка по центру до 16:9 и уменьшение ровно до размера окна клетки
fn make(p: &Path) -> Option<Img> {
    let mtime = std::fs::metadata(p).ok()?.mtime();
    let t = crate::icons::thumb(p, mtime, 192)?;
    let (w, h) = ((TW - 6) as u32, (TH - 6) as u32);
    // наибольший кусок с пропорциями клетки, как обои «заполнить»
    let (x, y, cw, ch) = crate::wall::cover_rect(t.width(), t.height(), w, h);
    let crop = image::imageops::crop_imm(&t, x, y, cw, ch).to_image();
    let r = image::imageops::resize(&crop, w, h, image::imageops::FilterType::Triangle);
    Some(crate::icons::from_rgba(&r))
}

/// нить миниатюр: берёт несделанную клетку (видимые строки, потом запасные), ждёт, когда окно
/// сдвинут; send — отдать готовую (false — получателя нет, выйти)
fn spawn(tiles: Arc<[PathBuf]>, q: Arc<(Mutex<Q>, Condvar)>, send: impl Fn(usize, Option<Img>) -> bool + Send + 'static) {
    let _ = std::thread::Builder::new().name("walls".into()).spawn(move || {
        let mut made = 0;
        loop {
            let i = {
                let (m, cv) = &*q;
                let Ok(mut g) = m.lock() else { return };
                loop {
                    if g.stop {
                        nemo_px::trim_heap();
                        return;
                    }
                    let (top, n) = (g.top, tiles.len());
                    if let Some(i) = window(top, n, 0).chain(window(top, n, SPARE)).find(|&i| !g.have[i]) {
                        g.have[i] = true;
                        break i;
                    }
                    // делать нечего: память больших декодов — системе, пока ждём
                    if made > 0 {
                        made = 0;
                        nemo_px::trim_heap();
                    }
                    let Ok(n) = cv.wait(g) else { return };
                    g = n;
                }
            };
            if !send(i, make(&tiles[i])) {
                return;
            }
            made += 1;
            if made % 8 == 0 {
                nemo_px::trim_heap();
            }
        }
    });
}

fn tile_rect(i: usize, top: usize) -> Option<R> {
    let row = i / COLS;
    if row < top || row >= top + ROWS {
        return None;
    }
    let (c, r) = ((i % COLS) as i32, (row - top) as i32);
    Some(R::new(GX + c * (TW + GAP), GY + r * (TH + LABEL + GAP), TW, TH))
}

/// тема, которую дала бы картинка (её акцент), или нынешняя, если акцента нет
fn card_theme(st: &State, acc: Option<u32>) -> nemo_px::theme::Theme {
    match acc {
        Some(a) => nemo_px::theme::Theme::new(a, st.set.tint, st.set.glass, st.set.lift, st.set.inner, st.set.light),
        None => st.t.clone(),
    }
}

/// карта руки на смещении d от передней: прямоугольник карты (картинка — внутри с полями) и масштаб
fn card_rect(d: i32, w: i32, h: i32) -> (R, f32) {
    // рука по высоте экрана: на 1080 строк — как задумано, на 720 — меньше, на 4K — не больше 1.3
    let g = (h as f32 / 1080.0).clamp(0.75, 1.3);
    let s = (1.0 - 0.13 * d.unsigned_abs() as f32) * g;
    // картинка масштабируется, место под текст — нет (буквы пиксельного шрифта одного размера)
    let (cw, ch) = (((TW + 10) as f32 * s) as i32, ((TH - 6) as f32 * s) as i32 + 76);
    // центр: шаг к краям короче (карты заходят одна на другую, как веер в руке)
    let mut x = (w / 2) as f32;
    for k in 1..=d.unsigned_abs() {
        let sk = 1.0 - 0.13 * k as f32;
        x += d.signum() as f32 * (TW + 10) as f32 * g * (0.5 + 0.5 * sk) * 0.62 * if k == 1 { 1.0 } else { 0.92 };
    }
    // дуга: середина выше, края ниже
    let lift = if d == 0 { (28.0 * g) as i32 } else { 0 };
    let drop = (d * d) as f32 * 6.0 * g;
    let bottom = h - (34.0 * g) as i32 - lift + drop as i32;
    (R::new(x as i32 - cw / 2, bottom - ch, cw, ch), s)
}

/// карта на дробном смещении (во время скольжения руки): между двумя соседними местами по той же дуге
fn card_at(df: f32, w: i32, h: i32) -> (R, f32) {
    let a = df.floor();
    let t = df - a;
    let (ra, sa) = card_rect(a as i32, w, h);
    if t < 0.001 {
        return (ra, sa);
    }
    let (rb, sb) = card_rect(a as i32 + 1, w, h);
    let l = |x: i32, y: i32| x + ((y - x) as f32 * t).round() as i32;
    (R::new(l(ra.x, rb.x), l(ra.y, rb.y), l(ra.w, rb.w), l(ra.h, rb.h)), sa + (sb - sa) * t)
}

/// скольжение руки к новой передней карте и подъём руки при открытии
pub const SLIDE: std::time::Duration = std::time::Duration::from_millis(180);
pub const RISE: std::time::Duration = std::time::Duration::from_millis(240);

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

/// маленькое пиксельное сердце (избранное): 7×6 клеток
fn heart(ui: &mut Ui, x: i32, y: i32, k: i32, c: crate::gfx::C) {
    const H: [&str; 6] = [" ## ## ", "#######", "#######", " ##### ", "  ###  ", "   #   "];
    for (j, row) in H.iter().enumerate() {
        for (i, ch) in row.chars().enumerate() {
            if ch == '#' {
                ui.cv.fill(R::new(x + i as i32 * k, y + j as i32 * k, k, k), c);
            }
        }
    }
}

/// колода (DH1, по мотивам swatch deck из оболочки dhrruvsharma, нарисовано по-своему): во весь экран; сверху — шапка и лента
/// цветов всей папки, внизу — рука карт веером; передняя карта — на самом столе (примерка), каждая карта — в цветах,
/// которые её картинка дала бы рабочему столу
pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    let wl = &st.walls;
    let n = wl.tiles.len();
    let own = crate::wall::own(&st.set);
    let is_on = |i: usize| if i == 0 { own.is_none() } else { own.as_deref() == Some(wl.tiles[i].as_path()) };
    let fav = |i: usize| i > 0 && st.set.wall_favs.iter().any(|f| Path::new(f) == wl.tiles[i].as_path());
    // колода прозрачна: под ней — настоящий стол с виджетами, баром и доком, уже в примеряемых обоях и цветах
    // ── шапка ──
    let hb = R::new(0, 0, w, 52);
    // подложка шапки — и под лентой с подсказкой: на светлых обоях подсказка иначе не читается
    ui.cv.fill(R::new(0, 0, w, if st.walls.peek { 82 } else { 98 }), t.bg.alpha(0.88));
    ui.cv.fill(R::new(0, hb.bottom(), w, 1), t.border);
    ui.cv.icon("image", 20, 18, 2, t.red);
    let title = (ui.tr)("обои").to_string();
    let tw = ui.f.width(crate::font::px(16), &title);
    ui.cv.text_in(ui.f, crate::font::px(16), R::new(46, 8, tw + 4, 34), &title, t.text_hi);
    let count = if n == 0 { String::new() } else if wl.more > 0 { format!("{} / {} +{}", wl.cur + 1, n, wl.more) } else { format!("{} / {}", wl.cur + 1, n) };
    let cw = ui.f.width(PX, &count);
    ui.cv.text_in(ui.f, PX, R::new(46 + tw + 14, 15, cw + 4, 22), &count, t.text_dim);
    // кому: столу, экрану входа или обоим
    let chips = [("стол", "target_desktop", Target::Desktop), ("логин", "target_login", Target::Login), ("оба", "target_both", Target::Both)];
    let mut x = (46 + tw + 14 + cw + 24).max(250);
    for (label, act, me) in chips {
        let bw = ui.w(PX, label) + 24;
        ui.button(R::new(x, 13, bw, 26), label, "", Tone::Plain, wl.target == me, true, Act::SWall(act));
        x += bw + 4;
    }
    x += 12;
    let sort = if st.set.wall_sort == "new" { "новые первыми" } else { "по имени" };
    let sw = ui.w(PX, sort) + 44;
    ui.button(R::new(x, 13, sw, 26), sort, "menu", Tone::Ghost, false, true, Act::SWall("sort"));
    x += sw + 8;
    let aw = ui.w(PX, "цвета по обоям") + 44;
    ui.button(R::new(x, 13, aw, 26), "цвета по обоям", "drop", Tone::Ghost, st.set.wall_accent, true, Act::SWall("accent"));
    // справа: папка, файл, закрыть
    ui.ghost(R::new(w - 34, 14, 24, 22), "close", Act::WallsBack);
    if wl.pick {
        ui.button(R::new(w - 44 - 140, 13, 136, 26), "другой файл…", "image", Tone::Plain, false, true, Act::WallsFile);
        ui.button(R::new(w - 44 - 140 - 112, 13, 106, 26), "папка…", "folder", Tone::Plain, false, true, Act::WallsDir);
    }
    if wl.peek {
        ui.text_in(PX, R::new(20, hb.bottom() + 8, w - 40, 20), "пробел — снова колода", t.text);
        return;
    }
    // ── лента цветов: вся папка одной полосой, скобка — рука, метки — избранное ──
    let rb = R::new(20, hb.bottom() + 10, w - 40, 10);
    if n > 0 {
        ui.cv.fill(rb, t.bg.alpha(0.7));
        for i in 0..n {
            let (x0, x1) = (rb.x + (rb.w as i64 * i as i64 / n as i64) as i32, rb.x + (rb.w as i64 * (i + 1) as i64 / n as i64) as i32);
            let c = match wl.accents.get(&i) {
                Some(Some(a)) => crate::gfx::C(0xff00_0000 | a),
                _ => t.border,
            };
            ui.cv.fill(R::new(x0, rb.y, (x1 - x0).max(1), rb.h), c);
            if fav(i) {
                ui.cv.fill(R::new(x0, rb.y - 4, (x1 - x0).max(2), 2), t.text_hi);
            }
            ui.zone(R::new(x0, rb.y - 4, (x1 - x0).max(1), rb.h + 8), Act::WallFront(i), Cur::Pointer);
        }
        let (a, b) = (wl.cur.saturating_sub(HAND), (wl.cur + HAND + 1).min(n));
        let (x0, x1) = (rb.x + (rb.w as i64 * a as i64 / n as i64) as i32, rb.x + (rb.w as i64 * b as i64 / n as i64) as i32);
        ui.cv.outline(R::new(x0 - 2, rb.y - 2, (x1 - x0) + 4, rb.h + 4), t.text_hi, 1);
    }
    let hint = "← → листать · Enter — поставить · F — избранное · пробел — взглянуть · Esc — закрыть";
    ui.text_in(PX, R::new(20, rb.bottom() + 6, w - 40, 20), hint, t.text_faint);
    if n == 0 {
        nemo_px::states::empty_state(ui, R::new(w / 2 - 220, h / 2 - 60, 440, 150), "image", "читаю папку…", "", None);
        return;
    }
    if n == 1 {
        nemo_px::states::empty_state(ui, R::new(w / 2 - 220, h / 2 - 60, 440, 150), "image", "в папке нет картинок (png, jpg, webp)", "выбери другую папку", None);
    }
    // ── рука: от краёв к середине, передняя — последней (сверху) ──
    // под рукой — лёгкая тень, чтобы карты читались на любых обоях
    let vh = (300.0 * (h as f32 / 1080.0).clamp(0.55, 1.3)) as i32;
    for k in 0..6 {
        ui.cv.fill(R::new(0, h - vh + k * vh / 6, w, vh / 6 + 1), t.bg.alpha(0.06 * (k + 1) as f32));
    }
    // движение руки (не при «меньше движения»): скольжение к новой передней карте и подъём при открытии
    let live = st.set.anim();
    let off = match wl.slide {
        Some((k, at)) if live => {
            let e = ease(at.elapsed().as_secs_f32() / SLIDE.as_secs_f32());
            if e < 1.0 {
                ui.anim = true;
            }
            k * (1.0 - e)
        }
        _ => 0.0,
    };
    let rise = match wl.opened {
        Some(at) if live => {
            let e = ease(at.elapsed().as_secs_f32() / RISE.as_secs_f32());
            if e < 1.0 {
                ui.anim = true;
            }
            ((1.0 - e) * 320.0) as i32
        }
        _ => 0,
    };
    let mut order: Vec<i32> = (1..=HAND as i32 + 1).rev().flat_map(|d| [-d, d]).collect();
    order.push(0);
    for d in order {
        let i = wl.cur as i64 + d as i64;
        if i < 0 || i >= n as i64 {
            continue;
        }
        let i = i as usize;
        let df = d as f32 + off;
        if df.abs() > HAND as f32 + 0.5 {
            continue;
        }
        let (mut r, s) = card_at(df, w, h);
        r.y += rise;
        let acc = wl.accents.get(&i).copied().flatten();
        let th = card_theme(st, acc);
        let front = d == 0;
        // тело карты — «поверхность» той темы; передняя — в рамке её акцента
        ui.cv.fill(r, th.surface);
        ui.cv.outline(r, if front { th.red } else { th.border }, if front { 2 } else { 1 });
        let pad = (8.0 * s) as i32;
        let pic = R::new(r.x + pad, r.y + pad, r.w - 2 * pad, ((TH - 6) as f32 * s) as i32);
        match wl.thumbs.get(&i) {
            Some(Some(img)) => ui.cv.image_scaled(img, pic, 1.0),
            Some(None) => ui.cv.icon_in("image", pic, 2, th.text_faint),
            None => ui.cv.fill(pic, th.bg),
        }
        if front && wl.set_now == Some(i) {
            // поставлено: плашка на карте, без анимации
            let label = crate::i18n::tr("✓ поставлено").to_string();
            let lw = ui.f.width(PX, &label) + 16;
            ui.cv.fill(R::new(pic.right() - lw - 4, pic.y + 4, lw, 22), th.red);
            ui.cv.text_in(ui.f, PX, R::new(pic.right() - lw + 4, pic.y + 6, lw, 18), &label, th.on_accent);
        } else if is_on(i) {
            ui.cv.fill(R::new(pic.right() - 18, pic.y + 2, 16, 16), th.red);
            ui.cv.icon("check", pic.right() - 14, pic.y + 6, 1, th.on_accent);
        }
        if fav(i) {
            heart(ui, pic.x + 6, pic.y + 6, 2, th.red);
        }
        // имя и полоса тонов; у передней — ещё и коды цветов
        let ly = pic.bottom() + (6.0 * s) as i32;
        let name = if i == 0 { crate::i18n::tr("пиксельные из палитры").to_string() } else { file_name(&wl.tiles[i]) };
        // имя — только у передней: боковые карты наполовину закрыты соседями, подписи там налезали бы одна на другую
        if front {
            let name = ui.f.elide(PX, &name, pic.w);
            ui.cv.text_in(ui.f, PX, R::new(pic.x, ly, pic.w, 18), &name, th.text_hi);
        }
        let tones = [th.bg, th.surface, th.red, th.ember, th.text];
        let cw = pic.w / 5;
        for (k, c) in tones.iter().enumerate() {
            let cr = R::new(pic.x + k as i32 * cw, ly + 22, cw - 2, 12);
            ui.cv.fill(cr, *c);
            ui.cv.outline(cr, th.border, 1);
            // коды цветов — у передней карты и только если влезают целиком
            let hex = format!("{:06x}", c.0 & 0xffffff);
            if front && ui.f.width(PX, &hex) <= cw {
                ui.cv.text_in(ui.f, PX, R::new(cr.x, cr.bottom() + 2, cw, 16), &hex, th.text_dim);
            }
        }
        if !front {
            ui.zone(r, Act::WallFront(i), Cur::Pointer);
        } else {
            ui.zone(r, Act::WallPick(i), Cur::Pointer);
        }
    }
    let _ = (Tone::Danger, GX, GY, GAP, LABEL, MAX);
}

impl App {
    /// открыть выбор (или закрыть, если открыт): back — из настроек, вернуться туда
    pub fn walls_open(&mut self, back: bool) {
        if self.st.modal == Some(Modal::Walls) {
            self.walls_back();
            return;
        }
        self.walls_start(back);
    }

    /// открыть (уже открытый — заново, на новой папке): папку читает нить, клетки придут в
    /// walls_listed. Wayland-нить диск не ждёт: в ~/Pictures бывают тысячи фото, папка — сетевой
    pub(crate) fn walls_start(&mut self, back: bool) {
        if self.st.modal != Some(Modal::Walls) {
            self.toggle_modal(Modal::Walls, false);
            if self.st.modal != Some(Modal::Walls) {
                return;
            }
        }
        let gen = self.st.walls.gen + 1;
        self.st.walls = Walls { gen, back, target: self.st.walls.target, pick: crate::proc::have("nemo-files"), ..Default::default() };
        let (wd, cur, tx, sort) = (self.st.set.wall_dir.clone(), crate::wall::own(&self.st.set), self.tx.clone(), self.st.set.wall_sort.clone());
        let _ = std::thread::Builder::new().name("walls-list".into()).spawn(move || {
            let d = dir(&wd, cur.as_deref());
            let (files, more) = list(&d, &sort);
            let _ = tx.send(Msg::WallsListed(gen, d, files, more));
            // кеш миниатюр общий с nemo-files: убрать старое (раз в сутки), уже после списка
            crate::icons::thumbs_tidy();
        });
        self.dirty(&SKind::Modal);
    }

    /// папка прочитана: клетки, текущие обои под клавиатурой и видны, нить миниатюр — с их строк
    pub fn walls_listed(&mut self, gen: u64, dir: PathBuf, files: Vec<PathBuf>, more: usize) {
        if gen != self.st.walls.gen || self.st.modal != Some(Modal::Walls) {
            return;
        }
        let tiles: Arc<[PathBuf]> = std::iter::once(crate::wall::generated()).chain(files).collect();
        let own = crate::wall::own(&self.st.set);
        let cur = own.and_then(|p| tiles.iter().skip(1).position(|t| *t == p).map(|i| i + 1)).unwrap_or(0);
        let top = (cur / COLS + 1).saturating_sub(ROWS);
        let q = Arc::new((Mutex::new(Q { top, have: vec![false; tiles.len()], stop: false }), Condvar::new()));
        let tx = self.tx.clone();
        spawn(tiles.clone(), q.clone(), move |i, img| tx.send(Msg::WallThumb(gen, i, img)).is_ok());
        let back = self.st.walls.back;
        self.st.walls = Walls { gen, dir, tiles, cur, top, back, more, worker: Some(Worker(q)), opened: Some(std::time::Instant::now()), ..Default::default() };
        self.dirty(&SKind::Modal);
    }

    /// закрыть; открыт из настроек — вернуться на вкладку «обои»
    pub fn walls_back(&mut self) {
        let back = self.st.walls.back;
        self.close_modal();
        if back {
            self.open_settings_tab("wall");
        }
    }

    /// отпустить миниатюры и нить (close_modal)
    pub fn walls_free(&mut self) {
        // закрыли, не выбрав: вернуть свои обои и свои цвета, сразу
        if self.st.wall_preview.take().is_some() {
            self.st.wall_instant = true;
            self.preview_accent(None);
            self.sync_wall();
        }
        let gen = self.st.walls.gen;
        self.st.walls = Walls { gen, ..Default::default() };
        nemo_px::trim_heap();
    }

    pub fn walls_thumb(&mut self, gen: u64, i: usize, img: Option<Img>) {
        let wl = &mut self.st.walls;
        if gen != wl.gen || self.st.modal != Some(Modal::Walls) {
            return;
        }
        if window(wl.top, wl.tiles.len(), SPARE).contains(&i) {
            if let Some(im) = &img {
                wl.accents.insert(i, crate::wall::accent_of_thumb(im, &self.st.set.wall_scheme));
            }
            wl.thumbs.insert(i, img.map(Rc::new));
            // запасные строки не видны: перерисовывать нечего
            if tile_rect(i, wl.top).is_some() {
                self.dirty(&SKind::Modal);
            }
        } else if let Some(w) = &wl.worker {
            // пока делалась, её прокрутили из виду: понадобится — сделается снова
            if let Ok(mut q) = w.0 .0.lock() {
                q.have[i] = false;
            }
        }
    }

    /// прокрутить так, чтобы клетка i была видна
    fn walls_show(&mut self, i: usize) {
        // миниатюры — у руки: передняя и по HAND с каждой стороны (и запасные)
        self.st.walls.top = i.saturating_sub(HAND);
        self.walls_sync();
    }

    /// окно сдвинулось: лишние миниатюры — отпустить, нити — новое окно
    fn walls_sync(&mut self) {
        let wl = &mut self.st.walls;
        let win = window(wl.top, wl.tiles.len(), SPARE);
        let gone: Vec<usize> = wl.thumbs.keys().copied().filter(|i| !win.contains(i)).collect();
        for i in &gone {
            wl.thumbs.remove(i);
        }
        if let Some(w) = &wl.worker {
            if let Ok(mut q) = w.0 .0.lock() {
                q.top = wl.top;
                for i in gone {
                    q.have[i] = false;
                }
            }
            w.0 .1.notify_all();
        }
        self.dirty(&SKind::Modal);
    }

    pub fn walls_scroll(&mut self, d: i32) {
        let n = self.st.walls.tiles.len();
        if n == 0 {
            return;
        }
        let to = (self.st.walls.cur as i64 + d as i64).clamp(0, n as i64 - 1) as usize;
        self.walls_front(to);
    }

    /// карта i — вперёд: показать её на столе и подтянуть миниатюры
    pub fn walls_front(&mut self, i: usize) {
        if i >= self.st.walls.tiles.len() {
            return;
        }
        // рука скользит от прежней передней к новой (далёкий прыжок — не больше трёх карт хода)
        let k = (i as f32 - self.st.walls.cur as f32).clamp(-3.0, 3.0);
        if k != 0.0 {
            self.st.walls.slide = Some((k, std::time::Instant::now()));
        }
        self.st.walls.cur = i;
        self.st.walls.peek = false;
        self.walls_show(i);
        self.walls_preview(i);
        self.dirty(&SKind::Modal);
    }

    /// выбрать: передняя карта растёт в обои (если анимации есть), потом обои ставятся
    /// выбрать: сразу поставить, без анимации; карта говорит «поставлено», колода остаётся открытой (Esc — закрыть)
    pub fn walls_choose(&mut self, i: usize) {
        if i != self.st.walls.cur {
            return self.walls_front(i);
        }
        let Some(p) = self.st.walls.tiles.get(i).cloned() else { return };
        self.st.wall_preview = None;
        self.st.wall_instant = true;
        // сначала обои (иначе пересчёт настроек на миг вернул бы прежние), потом примеренный акцент становится настоящим
        self.walls_set(&if i == 0 { String::new() } else { p.to_string_lossy().to_string() });
        if let Some(a) = self.st.accent_preview.take() {
            let hex = format!("#{a:06x}");
            self.st.set.accent = hex.clone();
            self.st.hex.set(&hex);
            self.settings_changed();
        }
        self.st.walls.set_now = Some(i);
        self.dirty(&SKind::Modal);
    }

    /// F: избранное — сердце на карте, метка на ленте
    pub fn walls_fav(&mut self) {
        let wl = &self.st.walls;
        let i = wl.cur;
        if i == 0 || i >= wl.tiles.len() {
            return;
        }
        let p = wl.tiles[i].to_string_lossy().to_string();
        let favs = &mut self.st.set.wall_favs;
        if let Some(k) = favs.iter().position(|f| *f == p) {
            favs.remove(k);
        } else {
            favs.push(p);
        }
        self.settings_changed();
        self.dirty(&SKind::Modal);
    }

    /// поставить обои отсюда (пусто — пиксельные): выбор здесь главнее skwd-wall
    fn walls_set(&mut self, p: &str) {
        let target = self.st.walls.target;
        if target != Target::Login {
            if self.st.skwd_drives() {
                self.st.set.wall_skwd = false;
            }
            self.set_wall(p);
        }
        if target != Target::Desktop {
            // экран входа: пиксельные из палитры (клетка 0) или своя картинка
            if p.is_empty() {
                self.st.set.greet_wall = "pixel".into();
            } else {
                self.st.set.greet_wall = "image".into();
                self.st.set.greet_wall_file = nemo_px::paths::expand(p).to_string_lossy().to_string();
            }
            self.settings_changed();
        }
    }


    /// примерить карточку i на самом столе (DH1): не сохраняется; закрытие выбора возвращает свои обои
    pub fn walls_preview(&mut self, i: usize) {
        if self.st.walls.target == Target::Login || self.st.walls.previewing == Some(i) {
            return;
        }
        let Some(p) = self.st.walls.tiles.get(i).cloned() else { return };
        self.st.walls.previewing = Some(i);
        self.st.walls.set_now = None;
        self.st.wall_preview = Some(if i == 0 { None } else { Some(p) });
        self.st.wall_instant = true;
        self.sync_wall();
        self.dirty(&SKind::Modal);
    }


    /// другая папка или файл — через окно выбора nemo-files. Выбор обоев на это время закрыт
    /// (он слой поверх окон, окно выбора открылось бы под ним), потом открывается снова
    pub fn walls_ask(&mut self, folder: bool) {
        let back = self.st.walls.back;
        let from = self.st.walls.dir.clone();
        self.close_modal();
        let tx = self.tx.clone();
        let title = crate::i18n::tr(if folder { "папка обоев" } else { "обои" }).to_string();
        std::thread::spawn(move || {
            let got = if folder {
                crate::proc::files_pick("dir", &from, &["--title", &title])
            } else {
                let pats: Vec<String> = crate::wall::IMAGES.iter().map(|e| format!("*.{e}")).collect();
                let filter = format!("Images|{}|image/png;image/jpeg;image/webp", pats.join(";"));
                crate::proc::files_pick("open", &from, &["--title", &title, "--filter", &filter])
            };
            let _ = tx.send(Msg::WallsAsked(folder, got, back));
        });
    }

    /// папка обоев из настроек: окно выбора nemo-files (настройки на это время закрыты: они слой
    /// поверх окон), потом выбор обоев на новой папке и назад в настройки; отмена — сразу назад
    pub fn wall_dir_ask(&mut self) {
        let s = &self.st.set;
        let from = if s.wall_dir.trim().is_empty() { nemo_px::paths::pictures() } else { nemo_px::paths::expand(&s.wall_dir) };
        self.close_modal();
        let tx = self.tx.clone();
        let title = crate::i18n::tr("папка обоев").to_string();
        std::thread::spawn(move || {
            let got = crate::proc::files_pick("dir", &from, &["--title", &title]);
            let _ = tx.send(Msg::WallDir(got));
        });
    }

    pub fn wall_dir_picked(&mut self, got: Option<String>) {
        match got {
            Some(d) => {
                self.st.set.wall_dir = d;
                self.walls_start(true);
            }
            None => self.open_settings_tab("wall"),
        }
    }

    /// в поле пути вписали папку: она — папка обоев, и выбор открывается на ней
    pub fn wall_dir_typed(&mut self, p: &str) -> bool {
        let p = p.trim();
        if p.is_empty() || !nemo_px::paths::expand(p).is_dir() {
            return false;
        }
        self.st.set.wall_dir = p.to_string();
        self.st.wall_field.set(&self.st.set.wallpaper.clone());
        self.st.field_focus = None;
        self.walls_open(true);
        true
    }

    /// ответ окна выбора: папка — открыть выбор на ней, файл — поставить обои, отмена — назад в выбор
    pub fn walls_asked(&mut self, folder: bool, got: Option<String>, back: bool) {
        match (folder, got) {
            (true, Some(d)) => {
                // сохранится само (flush); пересобирать тему и обои ради папки незачем
                self.st.set.wall_dir = d;
                self.walls_start(back);
            }
            (false, Some(p)) => {
                self.walls_set(&p);
                if back {
                    self.open_settings_tab("wall");
                }
            }
            (_, None) => self.walls_start(back),
        }
    }

    pub fn walls_key(&mut self, e: &KeyEvent) {
        let n = self.st.walls.tiles.len();
        let cur = self.st.walls.cur;
        let to = match e.keysym {
            Keysym::Escape if self.st.walls.peek => {
                self.st.walls.peek = false;
                self.dirty(&SKind::Modal);
                return;
            }
            Keysym::Escape => return self.walls_back(),
            Keysym::Return | Keysym::KP_Enter => return self.walls_choose(cur),
            Keysym::space => {
                self.st.walls.peek = !self.st.walls.peek;
                self.dirty(&SKind::Modal);
                return;
            }
            Keysym::Right | Keysym::Down | Keysym::Tab => cur + 1,
            Keysym::Left | Keysym::Up | Keysym::ISO_Left_Tab => cur.saturating_sub(1),
            Keysym::Page_Down => cur + ROWS,
            Keysym::Page_Up => cur.saturating_sub(ROWS),
            Keysym::Home => 0,
            Keysym::End => n.saturating_sub(1),
            _ => match crate::keys::latin_letter(e) {
                Some('F') => return self.walls_fav(),
                Some('S') => return self.walls_sort(),
                Some('R') if n > 1 => (nemo_px::time::unix_now() as usize).wrapping_mul(2654435761) % n,
                _ => return,
            },
        };
        self.walls_front(to.min(n.saturating_sub(1)));
    }

    /// S или кнопка: по имени ↔ новые первыми (колода перечитывается в новом порядке)
    pub fn walls_sort(&mut self) {
        self.st.set.wall_sort = if self.st.set.wall_sort == "new" { String::new() } else { "new".into() };
        self.settings_changed();
        let back = self.st.walls.back;
        self.walls_start(back);
    }
}

/// для `shot walls`: папка-образец с картинками в тонах палитры, без нити и диска
pub fn mock(st: &mut State) {
    // показ на своих обоях (offscreen, не снимок экрана): NEMO_SHOT_WALLDIR — папка с картинками
    if let Some(d) = std::env::var_os("NEMO_SHOT_WALLDIR") {
        let d = PathBuf::from(d);
        let (files, _) = list(&d, "");
        let tiles: Arc<[PathBuf]> = std::iter::once(PathBuf::from("/shot/wallpaper.png")).chain(files).collect();
        let cur = 4.min(tiles.len().saturating_sub(1));
        let mut thumbs = HashMap::new();
        let mut accents = HashMap::new();
        for i in 1..tiles.len().min(cur + HAND + 1) {
            let img = make(&tiles[i]);
            if let Some(im) = &img {
                accents.insert(i, crate::wall::accent_of_thumb(im, &st.set.wall_scheme));
            }
            thumbs.insert(i, img.map(Rc::new));
        }
        // за колодой — передняя карта во весь экран, как её показывает слой обоев (примерка)
        if let Ok(full) = image::open(&tiles[cur]) {
            let f = full.thumbnail(1920, 1920).to_rgba8();
            let px = f.pixels().map(|p| 0xff00_0000 | (p.0[0] as u32) << 16 | (p.0[1] as u32) << 8 | p.0[2] as u32).collect();
            st.wall = Some(Rc::new(Img { w: f.width() as i32, h: f.height() as i32, px }));
        }
        st.walls = Walls { gen: 1, dir: d, tiles, thumbs, accents, cur, top: cur.saturating_sub(HAND), back: true, pick: true, ..Default::default() };
        return;
    }
    // walls-accent: солнца разных цветов и акцент из обоев — на карточках видны разные полосы палитры (DH1)
    let colorful = st.set.wall_accent;
    let t = st.t;
    let names = ["dusk-field.png", "pixel-rain.jpg", "ash-city.png", "night-train.webp", "tokyo-2.jpg", "tokyo-10.jpg", "lantern.png", "snow-dither.png", "neon-alley.jpg", "moon-sea.png"];
    let dir = config::home().join("Pictures/Wallpapers");
    let tiles: Arc<[PathBuf]> = std::iter::once(PathBuf::from("/shot/wallpaper.png")).chain(names.iter().map(|n| dir.join(n))).collect();
    let (w, h) = (TW - 6, TH - 6);
    let tones = [t.bg, t.panel, t.surface_hi, t.dim, t.red, t.ember, t.text_dim];
    let mut thumbs = HashMap::new();
    let mut accents = HashMap::new();
    for i in 0..tiles.len() {
        // полосы горизонта и «солнце»: у каждой своя высота и тон, чтобы клетки различались
        let mut px = vec![0u32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let band = (y * 5 / h + i as i32) as usize % tones.len();
                let (sx, sy) = (w * (2 + i as i32 % 5) / 8, h / 3 + i as i32 % 3 * 6);
                let sun = (x - sx).pow(2) + (y - sy).pow(2) < (10 + i as i32 % 4 * 3).pow(2);
                let sun_c = if colorful { [0xe0503a, 0xe8a33a, 0x4fb36a, 0x3a8fe0, 0xa05ae0, 0xe05aa0, 0x3ac8c8, 0xd0d040, 0xe07a3a, 0x5a6ae0, 0x40a080][i % 11] } else { t.ember.0 & 0xffffff };
                let c = if sun { sun_c } else { tones[band].0 & 0xffffff };
                px[(y * w + x) as usize] = 0xff000000 | c;
            }
        }
        let img = Img { w, h, px };
        if colorful && i != 7 {
            accents.insert(i, crate::wall::accent_of_thumb(&img, &st.set.wall_scheme));
        }
        thumbs.insert(i, if i == 7 { None } else { Some(Rc::new(img)) });
    }
    st.walls = Walls { gen: 1, dir, tiles, thumbs, cur: 2, back: true, pick: true, accents, ..Default::default() };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nemo-walls-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn window_bounds() {
        // видимые строки и по SPARE запасных с каждой стороны, в номерах клеток (не зависит от размера сетки)
        assert_eq!(window(0, 100, SPARE), 0..(ROWS + SPARE) * COLS);
        assert_eq!(window(5, 100, SPARE), (5 - SPARE) * COLS..(5 + ROWS + SPARE) * COLS);
        assert_eq!(window(5, 12, SPARE), ((5 - SPARE) * COLS).min(12)..12);
        assert_eq!(window(9, 3, SPARE), 3..3);
        assert_eq!(window(5, 100, 0), 5 * COLS..(5 + ROWS) * COLS);
    }

    #[test]
    fn list_and_thumbs() {
        let d = tmp("list");
        // кеш миниатюр — во временной папке, не в настоящем ~/.cache. Другие тесты кеш не читают;
        // переменная возвращается в конце
        let was = std::env::var_os("XDG_CACHE_HOME");
        std::env::set_var("XDG_CACHE_HOME", d.join("cache"));
        image::RgbaImage::from_pixel(400, 300, image::Rgba([200, 40, 30, 255])).save(d.join("b10.png")).unwrap();
        image::RgbImage::from_pixel(1000, 200, image::Rgb([20, 40, 200])).save(d.join("b2.jpg")).unwrap();
        image::RgbaImage::from_pixel(90, 160, image::Rgba([0, 255, 0, 255])).save(d.join("A1.png")).unwrap();
        std::fs::write(d.join(".hidden.png"), b"x").unwrap();
        std::fs::write(d.join("notes.txt"), b"x").unwrap();
        std::fs::write(d.join("broken.png"), b"not a png").unwrap();
        let (v, more) = list(&d, "");
        let names: Vec<String> = v.iter().map(|p| file_name(p)).collect();
        assert_eq!(names, ["A1.png", "b2.jpg", "b10.png", "broken.png"]);
        assert_eq!(more, 0);
        // любая картинка — ровно в окно клетки, пропорции любые; битая — None
        for p in &v[..3] {
            let img = make(p).unwrap();
            assert_eq!((img.w, img.h), (TW - 6, TH - 6), "{}", p.display());
        }
        assert!(make(&v[3]).is_none());
        // второй раз — из кеша
        assert!(std::fs::read_dir(d.join("cache/nemo/thumbs")).unwrap().count() >= 3);
        match was {
            Some(v) => std::env::set_var("XDG_CACHE_HOME", v),
            None => std::env::remove_var("XDG_CACHE_HOME"),
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn worker_follows_the_window() {
        let d = tmp("worker");
        let tiles: Arc<[PathBuf]> = (0..60).map(|i| d.join(format!("{i}.png"))).collect();
        let q = Arc::new((Mutex::new(Q { top: 0, have: vec![false; tiles.len()], stop: false }), Condvar::new()));
        let (tx, rx) = std::sync::mpsc::channel();
        spawn(tiles, q.clone(), move |i, _| tx.send(i).is_ok());
        let w = Worker(q.clone());
        let got = |n: usize| -> Vec<usize> { (0..n).map(|_| rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap()).collect() };
        // сначала видимые строки, потом запасные
        let (vis, win0) = (ROWS * COLS, (ROWS + SPARE) * COLS);
        let a = got(win0);
        let mut first = a[..vis].to_vec();
        first.sort();
        assert_eq!(first, (0..vis).collect::<Vec<_>>());
        let mut all = a;
        all.sort();
        assert_eq!(all, (0..win0).collect::<Vec<_>>());
        assert!(rx.recv_timeout(std::time::Duration::from_millis(200)).is_err());
        // прокрутили к строке 8: новое окно, сделанное заново не делается
        q.0.lock().unwrap().top = 8;
        q.1.notify_all();
        let (lo, hi) = (((8 - SPARE) * COLS).max(win0), (8 + ROWS + SPARE) * COLS);
        let mut b = got(hi - lo);
        b.sort();
        assert_eq!(b, (lo..hi).collect::<Vec<_>>());
        // закрыли — нить выходит и роняет send
        drop(w);
        assert!(matches!(rx.recv_timeout(std::time::Duration::from_secs(5)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected)));
        let _ = std::fs::remove_dir_all(&d);
    }
}
