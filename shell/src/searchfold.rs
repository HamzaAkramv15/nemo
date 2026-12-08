// Поиск, который прощает: буквы без значков (é → e, ё → е, огласовки и формы алифа в арабском), запрос, набранный
// не в той раскладке («ашкуащч» или «بهقثبخء» → firefox), и одна опечатка (замена, пропуск, лишняя или переставленная буква).
// Чистые функции без состояния: вызываются только при наборе, в простое ничего не стоит.

/// буквы без значков, нижний регистр: «Café» → «cafe», «Ёлка» → «елка», «أَحمد» → «احمد»
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            // арабские огласовки, шадда, сукун, татвиль: не пишутся при поиске
            '\u{064B}'..='\u{0652}' | '\u{0670}' | '\u{0640}' => {}
            'أ' | 'إ' | 'آ' | 'ٱ' => out.push('ا'),
            'ى' => out.push('ي'),
            'ة' => out.push('ه'),
            'ؤ' => out.push('و'),
            'ئ' => out.push('ي'),
            'ё' => out.push('е'),
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => out.push('a'),
            'ç' | 'ć' | 'č' => out.push('c'),
            'ď' => out.push('d'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => out.push('e'),
            'ğ' => out.push('g'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => out.push('i'),
            'ł' | 'ľ' => out.push('l'),
            'ñ' | 'ń' | 'ň' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => out.push('o'),
            'ř' => out.push('r'),
            'ś' | 'š' | 'ş' => out.push('s'),
            'ť' | 'ţ' => out.push('t'),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'ź' | 'ż' | 'ž' => out.push('z'),
            'ß' => out.push_str("ss"),
            _ => out.push(c),
        }
    }
    out
}

/// клавиши US QWERTY и что на них в русской (ЙЦУКЕН) и арабской (xkb «ara») раскладке, в одном порядке
const LATIN: &str = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
const RUSSIAN: &str = "йцукенгшщзхъфывапролджэячсмитьбюё"; // i18n-ok
const ARABIC: &str = "ضصثقفغعهخحجدشسيبلاتنمكطئءؤرﻻىةوزذ";

fn remap(q: &str, from: &str, to: &str) -> Option<String> {
    let mut changed = false;
    let out: String = q
        .chars()
        .map(|c| match from.chars().position(|f| f == c) {
            Some(i) => {
                changed = true;
                to.chars().nth(i).unwrap_or(c)
            }
            None => c,
        })
        .collect();
    changed.then_some(out)
}

/// тот же запрос, будто набран в другой раскладке: русский или арабский набор → латиница, латиница → русский и арабский
/// (для программ с переведёнными названиями). Пустой список, если менять нечего.
pub fn layout_alts(q: &str) -> Vec<String> {
    let mut v = vec![];
    if q.chars().any(|c| RUSSIAN.contains(c)) {
        v.extend(remap(q, RUSSIAN, LATIN));
    }
    if q.chars().any(|c| ARABIC.contains(c)) {
        v.extend(remap(q, ARABIC, LATIN));
    }
    if q.chars().any(|c| c.is_ascii_alphabetic()) {
        v.extend(remap(q, LATIN, RUSSIAN));
        v.extend(remap(q, LATIN, ARABIC));
    }
    v
}

/// не больше одной правки между a и b (замена, вставка, удаление или две соседние буквы местами)
pub fn one_edit(a: &[char], b: &[char]) -> bool {
    let (la, lb) = (a.len(), b.len());
    if la.abs_diff(lb) > 1 {
        return false;
    }
    let p = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    if p == la && p == lb {
        return true;
    }
    if la == lb {
        // одна замена или перестановка соседних
        a[p + 1..] == b[p + 1..] || (p + 1 < la && a[p] == b[p + 1] && a[p + 1] == b[p] && a[p + 2..] == b[p + 2..])
    } else if la > lb {
        a[p + 1..] == b[p..]
    } else {
        a[p..] == b[p + 1..]
    }
}

/// запрос от четырёх букв похож на начало названия или одного из его слов с одной опечаткой
/// («fierfox», «firwfox», «telgram» → да; «fx» — слишком коротко, чтобы гадать)
pub fn typo_prefix(hay: &str, q: &str) -> bool {
    let qc: Vec<char> = q.chars().collect();
    if qc.len() < 4 {
        return false;
    }
    hay.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).any(|w| {
        let wc: Vec<char> = w.chars().collect();
        // начало слова той же длины, на букву короче или длиннее
        (qc.len().saturating_sub(1)..=qc.len() + 1).any(|n| n <= wc.len() && n > 0 && one_edit(&wc[..n], &qc))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn marks_and_letter_forms_are_ignored() {
        assert_eq!(fold("Café Crème"), "cafe creme");
        assert_eq!(fold("Ёлка"), "елка"); // i18n-ok
        assert_eq!(fold("أَحْمَد"), "احمد");
        assert_eq!(fold("مدرسة"), "مدرسه");
        assert_eq!(fold("Straße"), "strasse");
    }

    #[test]
    fn a_query_typed_in_the_wrong_layout_is_read_back() {
        assert!(layout_alts("ашкуащч").contains(&"firefox".to_string())); // i18n-ok
        assert!(layout_alts("بهقثبخء").contains(&"firefox".to_string()));
        assert!(layout_alts("ауо").contains(&"fej".to_string())); // i18n-ok
        // латиница → русская раскладка, для переведённых названий
        assert!(layout_alts("ntktuhfv").contains(&"телеграм".to_string())); // i18n-ok
        assert!(layout_alts("123").is_empty());
    }

    #[test]
    fn the_three_tables_line_up_key_for_key() {
        assert_eq!(LATIN.chars().count(), RUSSIAN.chars().count());
        assert_eq!(LATIN.chars().count(), ARABIC.chars().count());
    }

    #[test]
    fn one_edit_covers_each_kind_of_typo() {
        assert!(one_edit(&c("firefox"), &c("firefox")));
        assert!(one_edit(&c("firefox"), &c("firwfox")), "replaced");
        assert!(one_edit(&c("firefox"), &c("fierfox")), "swapped");
        assert!(one_edit(&c("firefox"), &c("firfox")), "missing");
        assert!(one_edit(&c("firefox"), &c("fireefox")), "extra");
        assert!(!one_edit(&c("firefox"), &c("fiwefxx")), "two edits");
        assert!(!one_edit(&c("firefox"), &c("fire")), "too short");
    }

    #[test]
    fn typos_match_the_start_of_a_word_from_four_letters() {
        assert!(typo_prefix("firefox", "fierf"));
        assert!(typo_prefix("telegram desktop", "telgram"));
        assert!(typo_prefix("mozilla firefox", "firwf"));
        assert!(!typo_prefix("firefox", "fxr"), "three letters: no guessing");
        assert!(!typo_prefix("thunderbird", "fierf"));
    }
}
