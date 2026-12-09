// Инструменты разработки репозитория (в установку не входят): tools/check.sh, tools/release.sh и
// tools/readme-shots.sh зовут их как `neri-dev <команда>`.
//
//   neri-dev check-docs [-v]            английские и русские документы — один текст
//   neri-dev check-i18n [ПАПКА …]       у каждой русской строки есть перевод
//   neri-dev i18n-todo КОД [ПАПКА]       непереведённые строки языка, по номерам (ПАПКА installer — установщик)
//   neri-dev i18n-add КОД ФАЙЛ [ПАПКА]   вписать переводы «номер<TAB>текст» в таблицу языка
//   neri-dev i18n-new РУС АНГЛ --pt ТЕКСТ [--de … --fr … --es … --uk … --pl …]   новая надпись во все таблицы шелла разом
//   neri-dev readme-art [#акцент]       картинки README
//   neri-dev changelog ВЕРСИЯ           «Unreleased» становится выпуском
//   neri-dev nar-hash ПАПКА             sha256 архива NAR (как у nix)
//   neri-dev flake-lock [МОДУЛИ]        flake.lock: модули по их тегам, без nix
//   neri-dev shots …                    помощники tools/readme-shots.sh

mod art;
mod docs;
mod flake;
mod i18n;
mod preview;
mod shots;
#[path = "../../src/recolor_data.rs"]
#[allow(dead_code)]
mod recolor_data;
#[path = "../../src/recolor_math.rs"]
#[allow(dead_code)]
mod recolor_math;

use std::path::PathBuf;

/// корень репозитория: ближайшая папка выше бинаря или текущей с install.sh
pub fn root() -> PathBuf {
    let from = |p: PathBuf| p.ancestors().find(|d| d.join("install.sh").is_file() && d.join("shell/Cargo.toml").is_file()).map(PathBuf::from);
    std::env::current_exe().ok().and_then(from).or_else(|| std::env::current_dir().ok().and_then(from)).unwrap_or_else(|| PathBuf::from("."))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or(&[]);
    std::process::exit(match args.first().map(String::as_str) {
        Some("check-docs") => docs::run(rest),
        Some("check-i18n") => i18n::run(rest),
        Some("i18n-todo") => i18n::todo(rest),
        Some("i18n-add") => i18n::add(rest),
        Some("i18n-new") => i18n::new_string(rest),
        Some("readme-art") => art::run(rest),
        Some("changelog") => docs::changelog(rest),
        Some("nar-hash") => flake::run_nar(rest),
        Some("flake-lock") => flake::run_lock(rest),
        Some("shots") => shots::run(rest),
        Some("preview") => preview::run(rest),
        _ => {
            eprintln!("neri-dev: check-docs [-v] | check-i18n [DIR…] | i18n-todo CODE [DIR|installer] | i18n-add CODE FILE [DIR|installer] | preview TARGET [--theme T] [--lang C] [--watch] [--open] | readme-art [#accent] | changelog VERSION | nar-hash DIR | flake-lock [MODULES] | shots …");
            2
        }
    });
}
