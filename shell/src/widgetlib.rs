// Личная библиотека дизайнов виджетов (WE-T1/T2, specs/WIDGET-ECOSYSTEM.md). Встроенные дизайны (widgetkind::Kind::designs) только читаются; свои
// дизайны лежат отдельными файлами в ~/.config/neri/designs/*.json: «сохранить как новый» никогда не пишет в чужой файл и не заменяет существующий
// (имя файла и имя дизайна всегда новые), оригинал остаётся как был. Файл версионный (schema), помнит, от чего пошёл (parent) и хранит настройки
// виджета целиком — вид, дизайн, размер, цвет, подложку, переключатели; позиция и номер при добавлении на стол берутся новые.

use crate::config::Widget;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SCHEMA: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Design {
    pub schema: u32,
    pub id: String,
    pub name: String,
    /// от чего пошёл: «вид:дизайн» (например «clock:washi»); пусто — с нуля
    pub parent: String,
    pub widget: Widget,
}

impl Default for Design {
    fn default() -> Self {
        Design { schema: SCHEMA, id: String::new(), name: String::new(), parent: String::new(), widget: Widget::default() }
    }
}

pub fn dir() -> PathBuf {
    neri_px::paths::config_dir().join("neri").join("designs")
}

/// короткое имя для файла: латиница, цифры и «-»; остальное — в «-»
fn slug(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { "design".into() } else { out.chars().take(40).collect() }
}

/// все свои дизайны по порядку имён файлов; битый файл или неизвестный вид пропускаются (и не удаляются)
pub fn all_in(dir: &Path) -> Vec<Design> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok()?;
            let mut d: Design = serde_json::from_str(&text).ok()?;
            crate::widgetkind::get(&d.widget.kind)?;
            if d.id.is_empty() {
                d.id = p.file_stem()?.to_string_lossy().into_owned();
            }
            if d.name.is_empty() {
                d.name = d.id.clone();
            }
            Some(d)
        })
        .collect()
}

/// образец для картинок (`shot`): библиотека не читается с диска, чтобы эталон не зависел от того, чьи файлы лежат в папке
static MOCK: std::sync::Mutex<Option<Vec<Design>>> = std::sync::Mutex::new(None);

pub fn set_mock(v: Option<Vec<Design>>) {
    if let Ok(mut m) = MOCK.lock() {
        *m = v;
    }
}

pub fn all() -> Vec<Design> {
    if let Some(v) = MOCK.lock().ok().and_then(|m| m.clone()) {
        return v;
    }
    all_in(&dir())
}

/// сохранить настройки виджета как НОВЫЙ дизайн: имя файла и имя свободны (при совпадении — «2», «3»…), существующее не трогается
pub fn save_new_in(dir: &Path, w: &Widget, name: &str) -> Result<Design, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let existing = all_in(dir);
    let mut n = 1;
    let (id, shown) = loop {
        let suffix = if n == 1 { String::new() } else { format!(" {n}") };
        let shown = format!("{name}{suffix}");
        let id = format!("{}{}", slug(name), if n == 1 { String::new() } else { format!("-{n}") });
        if !dir.join(format!("{id}.json")).exists() && !existing.iter().any(|d| d.name == shown) {
            break (id, shown);
        }
        n += 1;
        if n > 999 {
            return Err("too many designs with this name".into());
        }
    };
    let mut widget = w.clone();
    // это образец, а не экземпляр: ни места, ни номера, ни раскладки
    (widget.id, widget.x, widget.y, widget.fx, widget.fy, widget.on, widget.layout) = (0, -1, -1, -1.0, -1.0, true, String::new());
    let parent = format!("{}:{}", w.kind, w.design);
    let d = Design { schema: SCHEMA, id: id.clone(), name: shown, parent, widget };
    let text = serde_json::to_string_pretty(&d).map_err(|e| e.to_string())? + "\n";
    // create_new: ни при каких условиях не заменяет файл, который появился между проверкой и записью
    use std::io::Write;
    let path = dir.join(format!("{id}.json"));
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(d)
}

pub fn save_new(w: &Widget, name: &str) -> Result<Design, String> {
    save_new_in(&dir(), w, name)
}

/// убрать свой дизайн (только файл с этим id в папке дизайнов; встроенные удалять нечем)
pub fn delete_in(dir: &Path, id: &str) -> bool {
    if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
        return false;
    }
    std::fs::remove_file(dir.join(format!("{id}.json"))).is_ok()
}

pub fn delete(id: &str) -> bool {
    delete_in(&dir(), id)
}

/// переименовать свой дизайн: меняется только имя внутри файла (id и файл те же). Окно переименования придёт со Студией (WE-T2); пока работает и
/// проверяется тестом
#[cfg_attr(not(test), allow(dead_code))]
pub fn rename_in(dir: &Path, id: &str, name: &str) -> bool {
    let all = all_in(dir);
    let Some(mut d) = all.into_iter().find(|d| d.id == id) else { return false };
    d.name = name.to_string();
    let Ok(text) = serde_json::to_string_pretty(&d) else { return false };
    std::fs::write(dir.join(format!("{id}.json")), text + "\n").is_ok()
}

/// виджет для стола из дизайна: те же настройки, новое место и номер
pub fn instance(d: &Design, id: u32) -> Widget {
    let mut w = d.widget.clone();
    (w.id, w.x, w.y, w.fx, w.fy, w.on, w.layout) = (id, -1, -1, -1.0, -1.0, true, String::new());
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("neri-widgetlib-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn saving_makes_a_new_file_each_time_and_never_replaces() {
        let d = tmp("new");
        let mut w = Widget::new(5, "clock");
        w.design = "washi".into();
        let a = save_new_in(&d, &w, "Japanese clock").unwrap();
        let before = std::fs::read_to_string(d.join(format!("{}.json", a.id))).unwrap();
        w.size = "l".into();
        let b = save_new_in(&d, &w, "Japanese clock").unwrap();
        assert_ne!(a.id, b.id);
        assert_ne!(a.name, b.name);
        // первый файл не изменился ни на байт
        assert_eq!(std::fs::read_to_string(d.join(format!("{}.json", a.id))).unwrap(), before);
        assert_eq!(all_in(&d).len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_saved_design_keeps_the_choices_and_drops_the_place() {
        let d = tmp("keep");
        let mut w = Widget::new(9, "cal");
        (w.design, w.size, w.x, w.y, w.layout) = ("washi".into(), "l".into(), 300, 200, "aurora".into());
        let s = save_new_in(&d, &w, "Mine").unwrap();
        assert_eq!(s.parent, "cal:washi");
        let back = &all_in(&d)[0];
        assert_eq!((back.widget.design.as_str(), back.widget.size.as_str()), ("washi", "l"));
        let inst = instance(back, 42);
        assert_eq!((inst.id, inst.x, inst.y, inst.layout.as_str(), inst.on), (42, -1, -1, "", true));
        assert_eq!(inst.design, "washi");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn delete_and_rename_touch_only_the_named_design() {
        let d = tmp("ops");
        let w = Widget::new(1, "clock");
        let a = save_new_in(&d, &w, "One").unwrap();
        let b = save_new_in(&d, &w, "Two").unwrap();
        assert!(rename_in(&d, &a.id, "Uno"));
        let names: Vec<String> = all_in(&d).into_iter().map(|x| x.name).collect();
        assert!(names.contains(&"Uno".to_string()) && names.contains(&"Two".to_string()));
        assert!(!delete_in(&d, "../x") && !delete_in(&d, ""));
        assert!(delete_in(&d, &b.id));
        assert_eq!(all_in(&d).len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn broken_files_and_unknown_kinds_are_skipped_not_deleted() {
        let d = tmp("bad");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("junk.json"), "not json").unwrap();
        std::fs::write(d.join("alien.json"), r#"{"name":"x","widget":{"kind":"nope"}}"#).unwrap();
        assert!(all_in(&d).is_empty());
        assert!(d.join("junk.json").exists() && d.join("alien.json").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_library_lives_in_the_neri_config_folder() {
        assert!(dir().ends_with("neri/designs"), "{}", dir().display());
    }
}
