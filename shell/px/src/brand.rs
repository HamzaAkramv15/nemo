// Имя рабочего стола и его знак: пиксельная медуза (px/art). Знак стоит там, где раньше был иероглиф: экран блокировки, мастер
// первой настройки, «о шелле».

use crate::gfx::{C, R};
use crate::ui::{Action, Ui};

/// как называется рабочий стол на экране. Команды, папки и пакеты остаются neri: на них держатся
/// модули, обновления и конфиги тех, кто пришёл с neri
pub const NAME: &str = "Neri";

/// версия Neri. Версия пакетов (CARGO_PKG_VERSION, VERSION) остаётся версией neri, на которой Neri
/// стоит: от неё зависят обновление, откат и совместимость модулей, и менять её на 0.1 нельзя
pub const VERSION: &str = "0.1.0";

/// Медуза (знак Neri): готовые пиксельные картинки 16, 32 и 64 px (px/art, рисует px/art/jelly.js), свои цвета — фиолетовая
/// гамма; рисуется целыми клетками, без сглаживания. Одноцветный силуэт (fastfetch, перекраска значков) — её же прозрачность
static ART: [(&[u8], i32); 3] = [(include_bytes!("../art/jelly-16.png"), 16), (include_bytes!("../art/jelly-32.png"), 32), (include_bytes!("../art/jelly-64.png"), 64)];

/// RGBA картинки знака стороной `side` (16, 32 или 64)
fn art(side: i32) -> image::RgbaImage {
    let (bytes, _) = ART.iter().find(|a| a.1 == side).copied().unwrap_or(ART[1]);
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map(|i| i.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(side as u32, side as u32))
}

/// из какой картинки и во сколько раз: знак стороной 16·cell; чётная клетка — 32-px картинка (тоньше щупальца),
/// нечётная — 16-px, увеличенная целиком
fn pick(cell: i32) -> (i32, i32) {
    let cell = cell.max(1);
    if cell % 4 == 0 {
        (64, cell / 4)
    } else if cell % 2 == 0 {
        (32, cell / 2)
    } else {
        (16, cell)
    }
}

/// покрытие знака в коробке w×h пикселей: 0 или 255, силуэт медузы (квадратный) по высоте коробки, по центру
pub fn mask(w: i32, h: i32) -> Vec<u8> {
    let side = w.min(h).max(1);
    let src = art(64);
    let (x0, y0) = ((w - side) / 2, (h - side) / 2);
    let mut out = vec![0u8; (w.max(0) * h.max(0)) as usize];
    for j in 0..side {
        for i in 0..side {
            let (sx, sy) = ((i * 64 / side) as u32, (j * 64 / side) as u32);
            if src.get_pixel(sx, sy).0[3] > 127 {
                out[((y0 + j) * w + x0 + i) as usize] = 255;
            }
        }
    }
    out
}

/// цвета одноцветного знака по палитре рабочего стола (порядок как в `tone_index`): контур — тёмный акцент,
/// тело — акцент, блики — к яркому; в fastfetch и значках программ
pub fn tones(accent: C, deep: C, bright: C, bg: C) -> [C; 6] {
    [deep.lerp(bg, 0.35), bright, bright.lerp(accent, 0.4), bright.lerp(accent, 0.6), accent, accent.lerp(deep, 0.5)]
}

/// размер знака в пикселях при клетке `cell`: квадрат 16·cell
pub fn mark_size(cell: i32) -> (i32, i32) {
    (16 * cell, 16 * cell)
}

/// картинка, светлота каждой точки и размер (кеш: знак рисуется каждый кадр)
type Art = (i32, image::RgbaImage, Vec<f32>);

thread_local! {
    static CACHE: std::cell::RefCell<Option<Art>> = const { std::cell::RefCell::new(None) };
}

/// цвет по светлоте точки картинки (0..1) в палитре рабочего стола: тёмный контур → глубокий акцент → акцент → яркий →
/// самый контрастный (блик глаз). Знак носит цвета пользователя, а не свои: меняется вместе с темой
pub fn tint(t: &crate::theme::Theme, l: f32) -> C {
    // светлота картинки идёт примерно от 0.10 (тушь глаз и рта) до 0.9 (блик): растянуть на 0..1
    let u = ((l - 0.10) / 0.72).clamp(0.0, 1.0);
    let stops = [t.blood.lerp(t.bg, 0.55), t.blood, t.red, t.ember, t.text_hi];
    let x = u * (stops.len() - 1) as f32;
    let i = (x as usize).min(stops.len() - 2);
    stops[i].lerp(stops[i + 1], x - i as f32)
}

/// кадров в петле движения знака (по 125 мс: две секунды)
pub const FRAMES: u8 = 16;

/// сдвиг строки `row` картинки стороной `side` в кадре `frame`, в пикселях картинки: (по x, по y). Вся медуза чуть
/// покачивается вверх-вниз, купол стоит на месте по горизонтали, а по щупальцам идёт волна, растущая к концам
pub fn pose(side: i32, row: i32, frame: u8) -> (i32, i32) {
    let ph = (frame % FRAMES) as f32 / FRAMES as f32 * std::f32::consts::TAU;
    let k = side as f32 / 64.0;
    let dy = if ph.sin() > 0.35 { -1 } else { 0 };
    let bell = side as f32 * 0.38;
    let u = ((row as f32 - bell) / (side as f32 - bell)).clamp(0.0, 1.0);
    let dx = ((ph - row as f32 * 0.24 / k.max(0.25)).sin() * 1.6 * k.max(0.5) * u).round() as i32;
    (dx, dy)
}

/// нарисовать медузу; `fade` — 1.0 полный цвет, меньше — прозрачнее (как у знака на экране блокировки)
pub fn mark<A: Action>(ui: &mut Ui<A>, x: i32, y: i32, cell: i32, fade: f32) {
    mark_frame(ui, x, y, cell, fade, None);
}

/// то же, в кадре движения `frame` (0..FRAMES); None — неподвижная
pub fn mark_frame<A: Action>(ui: &mut Ui<A>, x: i32, y: i32, cell: i32, fade: f32, frame: Option<u8>) {
    let (side, k) = pick(cell);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.as_ref().map(|m| m.0) != Some(side) {
            let img = art(side);
            let lum = img.pixels().map(|p| (0.299 * p.0[0] as f32 + 0.587 * p.0[1] as f32 + 0.114 * p.0[2] as f32) / 255.0).collect();
            *c = Some((side, img, lum));
        }
        let (_, img, lum) = c.as_ref().expect("just filled");
        let t = ui.t;
        for (i, j, p) in img.enumerate_pixels() {
            let a = p.0[3];
            if a > 0 {
                let (dx, dy) = frame.map_or((0, 0), |f| pose(side, j as i32, f));
                let col = tint(&t, lum[(j * img.width() + i) as usize]).alpha(a as f32 / 255.0 * fade.clamp(0.0, 1.0));
                ui.cv.fill(R::new(x + (i as i32 + dx) * k, y + (j as i32 + dy) * k, k, k), col);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    /// силуэт — медуза: купол сверху по центру, щупальца вниз, пусто в углах
    #[test]
    fn the_mark_is_a_jellyfish() {
        let (w, h) = (64, 64);
        let m = super::mask(w, h);
        let at = |x: i32, y: i32| m[(y * w + x) as usize];
        assert_eq!(at(63, 0), 0, "top right corner is empty");
        assert_eq!(at(26, 18), 255, "the bell is solid");
        assert!((40..64).any(|y| (0..64).any(|x| at(x, y) == 255)), "the tentacles reach the lower half");
    }

    /// движение: петля замыкается, купол не уезжает вбок, щупальца идут волной, размах небольшой
    #[test]
    fn the_mark_moves_in_a_loop() {
        for row in 0..64 {
            assert_eq!(super::pose(64, row, 0), super::pose(64, row, super::FRAMES), "row {row}");
        }
        for f in 0..super::FRAMES {
            for row in 0..20 {
                assert_eq!(super::pose(64, row, f).0, 0, "the bell stays put sideways (frame {f}, row {row})");
            }
            for row in 0..64 {
                let (dx, dy) = super::pose(64, row, f);
                assert!(dx.abs() <= 2 && (-1..=0).contains(&dy), "a small move ({dx},{dy})");
            }
        }
        let tail: std::collections::HashSet<i32> = (0..super::FRAMES).map(|f| super::pose(64, 60, f).0).collect();
        assert!(tail.len() >= 3, "the tentacle tips sway: {tail:?}");
    }

    /// знак носит цвета пользователя: другой акцент — другой цвет, и тёмное остаётся темнее светлого
    #[test]
    fn the_mark_wears_the_users_colours() {
        use crate::theme::Theme;
        let red = Theme::new(0xc4161c, 0.0, 0.0, 0.0, 0.0, false);
        let blue = Theme::new(0x3a9fd0, 0.0, 0.0, 0.0, 0.0, false);
        assert_ne!(super::tint(&red, 0.5), super::tint(&blue, 0.5));
        let lum = |c: crate::gfx::C| { let (r, g, b) = c.rgbf(); 0.299 * r + 0.587 * g + 0.114 * b };
        assert!(lum(super::tint(&red, 0.15)) < lum(super::tint(&red, 0.45)) && lum(super::tint(&red, 0.45)) < lum(super::tint(&red, 0.8)));
    }

    #[test]
    fn every_size_is_whole_pixels() {
        for cell in 1..=8 {
            let (side, k) = super::pick(cell);
            assert_eq!(side * k, 16 * cell, "cell {cell}");
            assert_eq!(super::art(side).width() as i32, side);
        }
        assert_eq!(super::mark_size(4), (64, 64));
    }

    /// другая тема — другие цвета одноцветного знака
    #[test]
    fn the_mono_mark_wears_the_palette() {
        use crate::gfx::C;
        let a = super::tones(C::hex(0xc4161c), C::hex(0x5a0b0e), C::hex(0xff6a60), C::hex(0x0e0c0c));
        let b = super::tones(C::hex(0x3a9fd0), C::hex(0x0b3a52), C::hex(0x7fd0ff), C::hex(0x0c0e10));
        assert_ne!(a, b);
        assert_eq!(a[4], C::hex(0xc4161c));
    }
}
