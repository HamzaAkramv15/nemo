// Поиск по настройкам: каждая настройка — запись (вкладка, подпись, слова-синонимы). Запрос из поля поиска
// ищет по подписи (как она написана и как переведена на язык интерфейса), по синонимам и по названию вкладки;
// все слова запроса должны найтись. Результаты — страница вместо вкладки: щелчок открывает вкладку.
// Записи (setindex_data.rs) сделаны из подписей вкладок; тест the_index_covers_every_setting_label не даёт
// добавить настройку и забыть её здесь.

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::settings::tabs;
use crate::ui::{Act, Cur, Tone, Ui};

pub struct Entry {
    pub tab: &'static str,
    /// подпись, как в коде (по-русски, ключ перевода)
    pub label: &'static str,
    /// дополнительные слова: как ещё называют эту настройку
    pub kw: &'static str,
}

include!("setindex_data.rs");

/// слова запроса: по нижнему регистру, без пустых
pub fn words(q: &str) -> Vec<String> {
    q.to_lowercase().split_whitespace().map(str::to_string).collect()
}

/// подходит ли запись: каждое слово есть в подписи (русской или переведённой), синонимах или названии вкладки
pub fn matches(e: &Entry, q: &str) -> bool {
    let w = words(q);
    if w.is_empty() {
        return false;
    }
    let tab = crate::settings::find(e.tab).map(|t| format!("{} {}", t.name, crate::i18n::tr(t.name))).unwrap_or_default();
    let hay = format!("{} {} {} {}", e.label, crate::i18n::tr(e.label), e.kw, tab).to_lowercase();
    w.iter().all(|x| hay.contains(x.as_str()))
}

/// найденные настройки: сначала те, где слово в самой подписи, потом по синонимам
pub fn search(q: &str) -> Vec<&'static Entry> {
    let mut v: Vec<(u8, &'static Entry)> = INDEX
        .iter()
        .filter(|e| matches(e, q))
        .map(|e| {
            let label = format!("{} {}", e.label, crate::i18n::tr(e.label)).to_lowercase();
            let in_label = words(q).iter().all(|w| label.contains(w.as_str()));
            (if in_label { 0 } else { 1 }, e)
        })
        .collect();
    v.sort_by_key(|(rank, _)| *rank);
    v.into_iter().map(|(_, e)| e).collect()
}

/// вкладка, у которой есть подходящая запись (для списка вкладок слева)
pub fn tab_has_hit(tab: &str, q: &str) -> bool {
    INDEX.iter().any(|e| e.tab == tab && matches(e, q))
}

pub const ROW: i32 = 54;
/// высота строки результата (без промежутка) и отступ первой строки под счётчиком
pub const ROW_H: i32 = ROW - 6;
pub const FIRST: i32 = 28;

/// куда прокрутить, чтобы строка `i` была видна целиком: (текущий сдвиг, высота окна) → новый сдвиг; первая строка тянет за собой счётчик
pub fn scroll_to_show(i: usize, off: i32, view: i32) -> i32 {
    let top = FIRST + i as i32 * ROW;
    let bottom = top + ROW_H;
    if i == 0 || top < off {
        if i == 0 { 0 } else { top - 6 }
    } else if bottom + 8 > off + view {
        bottom + 8 - view
    } else {
        off
    }
}

/// байтовые отрезки показанной подписи, где нашлись слова запроса (без учёта регистра); пересекающиеся склеены
pub fn spans(shown: &str, q: &str) -> Vec<(usize, usize)> {
    let lower = shown.to_lowercase();
    if lower.len() != shown.len() {
        return vec![];
    }
    let mut v: Vec<(usize, usize)> = vec![];
    for w in words(q) {
        if let Some(i) = lower.find(w.as_str()) {
            v.push((i, i + w.len()));
        }
    }
    v.sort();
    let mut out: Vec<(usize, usize)> = vec![];
    for (a, b) in v {
        match out.last_mut() {
            Some(l) if a <= l.1 => l.1 = l.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out.retain(|(a, b)| shown.is_char_boundary(*a) && shown.is_char_boundary(*b));
    out
}

/// группа, в которой лежит вкладка (для строки «группа › вкладка»)
fn group_of(tab: &str) -> &'static str {
    crate::settings::GROUPS.iter().find(|g| g.1.iter().any(|t| t.id == tab)).map(|g| g.0).unwrap_or("")
}

/// какая строка выбрана: Enter открывает её; сбрасывается на первую при новом запросе
pub fn selected(st: &State, q: &str, n: usize) -> usize {
    if st.search_sel.0 == q { st.search_sel.1.min(n.saturating_sub(1)) } else { 0 }
}

/// найденные настройки, по одной на строку: значок вкладки, подпись с подсвеченным совпадением, «группа › вкладка»;
/// выбранная строка (стрелки, наведение) подсвечена, Enter открывает её вкладку
pub fn draw_results(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let q = st.search_field.text.trim().to_string();
    let hits = search(&q);
    let mut y = b.y;
    if hits.is_empty() {
        ui.cv.icon("search", b.x + b.w / 2 - 14, y + 40, 4, t.text_faint);
        ui.text_center(PX, R::new(b.x, y + 84, b.w, 24), "ничего не нашлось", t.text_dim);
        ui.text_center(PX, R::new(b.x, y + 110, b.w, 24), "попробуй другое слово: кофе, ночь, часы, звук", t.text_faint);
        return;
    }
    let shown_n = hits.len().min(40);
    let sel = selected(st, &q, shown_n);
    let count = if hits.len() > 40 { crate::tf!("показаны первые 40 из {}", "showing the first 40 of {}", "mostrando os primeiros 40 de {}", hits.len()) } else { crate::tf!("найдено: {}", "found: {}", "encontrados: {}", hits.len()) };
    ui.text_in(PX, R::new(b.x, y, b.w, 20), &count, t.text_faint);
    y += FIRST;
    for (i, e) in hits.iter().take(40).enumerate() {
        let r = R::new(b.x, y, b.w, ROW_H);
        let tab = crate::settings::find(e.tab);
        let tab_name = tab.map(|x| x.name).unwrap_or("");
        let icon = tab.map(|x| x.icon).unwrap_or("gear");
        let on = i == sel || ui.hover(r);
        ui.button(r, "", "", Tone::Ghost, false, true, Act::STab(e.tab));
        if i == sel {
            // выбранная строка: подкладка цвета акцента под текстом и полоска слева (кнопка-призрак прозрачная)
            ui.cv.fill(r, t.red.alpha(0.16));
            ui.cv.fill(R::new(r.x, r.y, 3, r.h), t.red);
        }
        ui.cv.icon(icon, r.x + 14, r.y + (r.h - 14) / 2, 2, if on { t.red } else { t.text_dim });
        let tx = r.x + 44;
        let label = crate::i18n::tr(e.label);
        let lr = R::new(tx, r.y + 4, r.w - 44 - 40, 20);
        for (a, z) in spans(label, &q) {
            let x0 = tx + ui.w(PX, &label[..a]);
            let wd = ui.w(PX, &label[a..z]);
            ui.cv.fill(R::new(x0, lr.y + 2, wd, lr.h - 4), t.red.alpha(0.30));
        }
        ui.text_in(PX, lr, label, t.text);
        let group = crate::i18n::tr(group_of(e.tab));
        let crumb = format!("{} › {}", group, crate::i18n::tr(tab_name));
        ui.text_in(PX, R::new(tx, r.y + 24, r.w - 44 - 40, 20), &crumb, t.text_faint);
        if i == sel {
            ui.text_right(PX, R::new(r.x, r.y, r.w - 12, r.h), "enter", t.text_faint);
        }
        ui.zone(r, Act::STab(e.tab), Cur::Pointer);
        y += ROW;
    }
    let _ = tabs;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_follows_the_selection() {
        let view = 400;
        assert_eq!(scroll_to_show(0, 120, view), 0, "the first row brings the count line back");
        assert_eq!(scroll_to_show(2, 0, view), 0, "a visible row does not scroll");
        let last_visible = (view - FIRST - ROW_H - 8) / ROW;
        assert_eq!(scroll_to_show(last_visible as usize, 0, view), 0);
        let below = scroll_to_show(last_visible as usize + 3, 0, view);
        assert!(below > 0 && FIRST + (last_visible + 3) * ROW + ROW_H + 8 <= below + view, "a row below the edge is brought fully into view");
        assert!(scroll_to_show(3, 900, view) < 900, "scrolling up when the row is above");
    }

    #[test]
    fn matches_are_marked_in_the_shown_label() {
        assert_eq!(spans("coffee on its own", "cof"), vec![(0, 3)]);
        assert_eq!(spans("coffee on its own", "own cof"), vec![(0, 3), (14, 17)]);
        assert_eq!(spans("coffee", "cof fee"), vec![(0, 6)], "touching or overlapping marks merge");
        assert!(spans("кофе", "zzz").is_empty());
        assert_eq!(spans("Кофе дома", "КОФ"), vec![(0, 6)], "case is ignored in any alphabet"); // i18n-ok
    }

    /// подписи из вызовов toggle/slider/opt_btn/num_btn в файлах вкладок: первая строка после R::new(…)
    fn labels_in(src: &str) -> Vec<String> {
        let mut out = vec![];
        for name in ["toggle(", "slider(", "opt_btn(", "num_btn("] {
            let mut rest = src;
            while let Some(p) = rest.find(name) {
                rest = &rest[p + name.len()..];
                let Some(r) = rest.find("R::new(") else { continue };
                // сначала должен идти R::new — не дальше первых 40 знаков (иначе это чужой вызов)
                if r > 40 {
                    continue;
                }
                let after = &rest[r..];
                let Some(close) = after.find(')') else { continue };
                let tail = after[close + 1..].trim_start_matches([',', ' ']);
                if let Some(s) = tail.strip_prefix('"') {
                    if let Some(e) = s.find('"') {
                        out.push(s[..e].to_string());
                    }
                }
            }
        }
        out
    }

    /// каждая подпись настройки из файлов вкладок есть в указателе: новая настройка без записи ломает тест
    #[test]
    fn the_index_covers_every_setting_label() {
        let files = [
            ("settabs.rs", include_str!("settabs.rs")),
            ("bartab.rs", include_str!("bartab.rs")),
            ("wall.rs", include_str!("wall.rs")),
            ("displays.rs", include_str!("displays.rs")),
            ("login.rs", include_str!("login.rs")),
            ("agents.rs", include_str!("agents.rs")),
            ("games.rs", include_str!("games.rs")),
            ("bttab.rs", include_str!("bttab.rs")),
            ("fonttab.rs", include_str!("fonttab.rs")),
            ("animtab.rs", include_str!("animtab.rs")),
            ("updtab.rs", include_str!("updtab.rs")),
            ("sysupd.rs", include_str!("sysupd.rs")),
            ("phone.rs", include_str!("phone.rs")),
            ("diagtab.rs", include_str!("diagtab.rs")),
        ];
        let mut missing = vec![];
        for (f, src) in files {
            for l in labels_in(src) {
                if !INDEX.iter().any(|e| e.label == l) {
                    missing.push(format!("{f}: «{l}»"));
                }
            }
        }
        assert!(missing.is_empty(), "settings without an index entry (add them to setindex_data.rs):\n{}", missing.join("\n"));
    }

    /// у каждой записи есть настоящая вкладка
    #[test]
    fn every_entry_points_at_a_real_tab() {
        for e in INDEX {
            assert!(crate::settings::find(e.tab).is_some(), "{}: no tab {}", e.label, e.tab);
        }
    }

    /// по синонимам и по-английски находится нужная вкладка
    #[test]
    fn people_find_things_by_the_words_they_use() {
        let tab_of = |q: &str| search(q).first().map(|e| e.tab);
        assert_eq!(tab_of("caffeine"), Some("comfort"));
        assert_eq!(tab_of("keep awake"), Some("comfort"));
        assert_eq!(tab_of("night light"), Some("comfort"));
        assert_eq!(tab_of("12 hour"), Some("region"));
        assert_eq!(tab_of("hijri"), Some("region"));
        assert_eq!(tab_of("weekend"), Some("region"));
        assert_eq!(tab_of("blur"), Some("look"));
        assert!(search("zzzz nothing").is_empty());
        assert!(search("   ").is_empty());
    }
}
