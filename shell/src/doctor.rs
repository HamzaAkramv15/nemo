// `nemo doctor` и `nemo status`: что есть в системе и что работает. Шелл без внешних программ не
// падает — просто гаснет то, чему они нужны; doctor говорит, что именно и почему.
// Службы D-Bus — кто держит имя (процесс по pid), а не «есть ли пакет».
// i18n: inline pairs

use nemo_px::paths::pids;
use crate::cmd::Sty;

/// программа → для чего (RU, EN); true — без неё не работает основное
pub(crate) const DEPS: &[(&str, &str, &str, bool)] = &[
    ("niri", "композитор", "the compositor", true),
    ("setsid", "запуск программ", "launching programs", true),
    ("grim", "скриншоты, шторка", "screenshots, the curtain", false),
    ("wl-copy", "буфер обмена", "clipboard", false),
    ("wl-paste", "буфер обмена", "clipboard", false),
    ("gio", "телефоны и сеть в файлах (gvfs)", "phones and network in files (gvfs)", false),
    ("cliphist", "история буфера", "clipboard history", false),
    ("pactl", "звук", "sound", false),
    ("parec", "визуализатор музыки", "music visualizer", false),
    ("playerctl", "музыка в баре", "music in the bar", false),
    ("nmcli", "Wi-Fi", "Wi-Fi", false),
    ("brightnessctl", "яркость с клавиш", "brightness keys", false),
    ("fc-match", "шрифты", "fonts", false),
    ("curl", "обложки музыки из сети", "album covers from the web", false),
    ("xdg-open", "открыть файл настроек", "opening the settings file", false),
    ("ffmpegthumbnailer", "миниатюры видео в файлах", "video thumbnails in files", false),
    ("bsdtar", "архивы в файлах", "archives in files", false),
    ("udisksctl", "флешки и диски", "USB drives", false),
    ("git", "обновления", "updates", false),
    ("wlsunset", "ночной свет", "night light", false),
    ("tesseract", "текст со скриншота", "text from screenshots", false),
    ("zbarimg", "QR-коды со скриншота", "QR codes from screenshots", false),
    ("cargo", "сборка обновлений", "building updates", false),
    ("ssh-keygen", "проверка подписи выпусков", "release signature check", false),
];

pub fn which(c: &str) -> bool {
    // pictures (NEMO_FROZEN_NOW) must not depend on the programs installed on the machine they are made on
    if std::env::var_os("NEMO_FROZEN_NOW").is_some() {
        return false;
    }
    nemo_px::paths::find_exe(c).is_some()
}

/// сам шелл: nemo-shell (или nemo) без команды либо с `run`; `nemo update apply` и прочие команды
/// CLI — тоже процессы nemo-shell, их за шелл не считаем
pub(crate) fn shell_pids() -> Vec<u32> {
    let Ok(rd) = std::fs::read_dir("/proc") else { return vec![] };
    rd.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| {
            let c = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let parts: Vec<String> = c.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).to_string()).collect();
            let exe = parts.first().map(|f| f.rsplit('/').next().unwrap_or("").to_string()).unwrap_or_default();
            (exe == "nemo-shell" || exe == "nemo") && (parts.len() == 1 || (parts.len() == 2 && parts[1] == "run"))
        })
        .collect()
}

pub(crate) fn pss_mb(pid: u32) -> f32 {
    std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok().and_then(|t| crate::sys::kv_num(&t, "Pss:")).map(|k| k as f32 / 1024.0).unwrap_or(0.0)
}

/// кто держит имя на шине: имя процесса или None
fn owner(c: &zbus::blocking::Connection, name: &str) -> Option<String> {
    let p = zbus::blocking::fdo::DBusProxy::new(c).ok()?;
    let n = zbus::names::BusName::try_from(name).ok()?;
    let o = p.get_name_owner(n.clone()).ok()?;
    let pid = p.get_connection_unix_process_id(zbus::names::BusName::from(o)).ok();
    // имя программы: comm обрезан до 15 знаков («xdg-desktop-por»), тогда — из пути (свои
    // процессы) или из argv[0], если comm — его начало (у системных exe не прочитать)
    let prog = |pid: u32| {
        let base = |s: &str| std::path::Path::new(s).file_name().map(|n| n.to_string_lossy().to_string());
        let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string())?;
        if comm.len() < 15 {
            return Some(comm);
        }
        let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok().and_then(|p| base(&p.to_string_lossy()));
        let arg0 = std::fs::read(format!("/proc/{pid}/cmdline")).ok().and_then(|c| c.split(|b| *b == 0).next().and_then(|a| base(&String::from_utf8_lossy(a))));
        exe.or(arg0).filter(|n| n.starts_with(&comm)).or(Some(comm))
    };
    Some(pid.and_then(prog).unwrap_or_else(|| "?".into()))
}
fn activatable(c: &zbus::blocking::Connection, name: &str) -> bool {
    zbus::blocking::fdo::DBusProxy::new(c).ok().and_then(|p| p.list_activatable_names().ok()).map(|l| l.iter().any(|n| n.as_str() == name)).unwrap_or(false)
}

// ── the same rows, as data: `nemo doctor --json` (the monitor reads it). One code path: the rows of every check go through `line` and
// `sec`, which print them or, when a collector is set, keep them. The text and the JSON can therefore never disagree.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// ok | note | warn | bad
    pub status: &'static str,
    pub name: String,
    pub detail: String,
    /// the command that fixes it, when the check knows one
    pub fix: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sec {
    pub title: String,
    pub rows: Vec<Row>,
}

thread_local! {
    static COLLECT: std::cell::RefCell<Option<Vec<Sec>>> = const { std::cell::RefCell::new(None) };
}

fn collecting() -> bool {
    COLLECT.with(|c| c.borrow().is_some())
}

/// the colours and the mark of a styled mark string, as a status word
pub fn status_of(mark: &str) -> &'static str {
    if mark.contains('✓') {
        "ok"
    } else if mark.contains('✕') {
        "bad"
    } else if mark.contains('!') {
        "warn"
    } else {
        "note"
    }
}

fn plain(s: &str) -> String {
    // remove terminal colour sequences (ESC [ … m)
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            for d in it.by_ref() {
                if d == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn sec(y: &Sty, name: &str) {
    if collecting() {
        COLLECT.with(|c| c.borrow_mut().as_mut().unwrap().push(Sec { title: name.to_string(), rows: vec![] }));
    } else {
        y.section(name);
    }
}

fn line(y: &Sty, mark: &str, what: &str, note: &str) {
    if collecting() {
        COLLECT.with(|c| {
            let mut b = c.borrow_mut();
            let v = b.as_mut().unwrap();
            if v.is_empty() {
                v.push(Sec { title: String::new(), rows: vec![] });
            }
            v.last_mut().unwrap().rows.push(Row { status: status_of(mark), name: what.to_string(), detail: plain(note), fix: String::new() });
        });
        return;
    }
    // длинное имя не налезает на пояснение: хотя бы два пробела (найдено в ВМ: «config.kdlvalidates»)
    let pad = 22usize.saturating_sub(what.chars().count()).max(2);
    println!("   {mark} {}{}{}", what, " ".repeat(pad), y.dim(note));
}

/// the command that fixes the row above (bold in the text, a field in the data)
fn fix(y: &Sty, text: &str) {
    if collecting() {
        COLLECT.with(|c| {
            if let Some(r) = c.borrow_mut().as_mut().and_then(|v| v.last_mut()).and_then(|s| s.rows.last_mut()) {
                r.fix = plain(text);
            }
        });
    } else {
        println!("   {}", y.bold(text));
    }
}

/// the whole check as data
pub fn gather_rows(y: &Sty) -> (Vec<Sec>, u32) {
    COLLECT.with(|c| *c.borrow_mut() = Some(vec![]));
    let mut problems = 0;
    gather(y, &mut problems);
    let v = COLLECT.with(|c| c.borrow_mut().take()).unwrap_or_default();
    (v.into_iter().filter(|s| !s.rows.is_empty()).collect(), problems)
}

/// the JSON of `nemo doctor --json` (schema 1)
pub fn to_json(sections: &[Sec], problems: u32, at: u64, lang: &str) -> serde_json::Value {
    serde_json::json!({
        "schema": 1,
        "at": at,
        "lang": lang,
        "problems": problems,
        "sections": sections.iter().map(|s| serde_json::json!({
            "title": s.title,
            "rows": s.rows.iter().map(|r| serde_json::json!({ "status": r.status, "name": r.name, "detail": r.detail, "fix": r.fix })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

pub fn run_json(y: &Sty) -> i32 {
    let (secs, problems) = gather_rows(y);
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    println!("{}", serde_json::to_string_pretty(&to_json(&secs, problems, at, &crate::i18n::code())).unwrap_or_default());
    i32::from(problems > 0)
}

/// экран входа: nemo-greet стоит, greetd — менеджер входа, вид шелла до него доходит, как прошёл
/// последний запуск (greet-session пишет его в /var/lib/nemo-greet/log)
fn login(y: &Sty) {
    let greet = crate::login::installed();
    if !greet && !std::path::Path::new("/usr/share/sddm/themes/nemo").exists() {
        return;
    }
    sec(y, &crate::tf!("экран входа", "login screen", "tela de login"));
    if !greet {
        line(y, &y.warn("·"), "SDDM", &crate::tf!("тема Nemo до 2.6; свой экран входа: nemo setup", "the Nemo theme of before 2.6; our own login screen: nemo setup", "o tema Nemo de antes da 2.6; nossa própria tela de login: nemo setup"));
        return;
    }
    line(y, &y.ok("✓"), "nemo-greet", &crate::login::greet_bin().map(|p| p.display().to_string()).unwrap_or_default());
    match crate::login::dm() {
        Some(false) => line(y, &y.warn("·"), "greetd", &crate::tf!("не менеджер входа: nemo setup", "not the login manager: nemo setup", "não é o gerenciador de login: nemo setup")),
        _ => line(y, &y.ok("✓"), "greetd", &crate::tf!("менеджер входа", "the login manager", "o gerenciador de login")),
    }
    if crate::login::writable() {
        line(y, &y.ok("✓"), &crate::tf!("вид", "look", "visual"), &crate::login::dir().display().to_string());
    } else {
        line(y, &y.warn("·"), &crate::tf!("вид", "look", "visual"), &crate::tf!("папка не твоя: экран входа не идёт за шеллом", "the folder is not yours: the login screen does not follow the shell", "a pasta não é sua: a tela de login não acompanha o shell"));
    }
    let last = crate::login::last_result();
    if !last.is_empty() {
        let bad = last.split(' ').nth(2).is_some_and(|w| w == "fail" || w == "text");
        let mark = if bad { y.warn("·") } else { y.ok("✓") };
        line(y, &mark, &crate::tf!("последний запуск", "last start", "última inicialização"), &format!("{last} · nemo login log"));
    }
    if let Some(cmd) = sddm_unused(&last) {
        line(y, &y.warn("·"), "SDDM", &crate::tf!("стоит, но не нужен: убери, если им не пользуется KDE или другой стол", "installed but unused: remove it unless KDE or another desktop uses it", "instalado, mas sem uso: remova se o KDE ou outra área de trabalho não o usar"));
        fix(y, &cmd);
    }
}

/// SDDM остался после перехода на greetd (до 2.6 его ставил сам установщик): пакет есть, службы нет.
/// Команда удаления — только когда greetd уже менеджер входа и новый экран входа хоть раз впустил
/// (последний запуск «ok»): чужой стол (KDE) решает сам, удалять ли, поэтому только подсказка
fn sddm_unused(last: &str) -> Option<String> {
    let ok = last.split(' ').nth(2) == Some("ok");
    if !ok || crate::login::dm() != Some(true) || !which("sddm") {
        return None;
    }
    let su = if which("sudo") || !which("doas") { "sudo" } else { "doas" };
    let rm = [
        ("pacman", "pacman -Rns sddm"),
        ("dnf", "dnf remove sddm"),
        ("apt-get", "apt autoremove --purge sddm"),
        ("zypper", "zypper remove --clean-deps sddm"),
        ("xbps-remove", "xbps-remove -R sddm"),
        ("apk", "apk del sddm"),
        ("emerge", "emerge --depclean x11-misc/sddm"),
    ];
    rm.iter().find(|(pm, _)| which(pm)).map(|(_, c)| format!("{su} {c}"))
}

/// службы D-Bus: (имя, для чего RU, EN); ours — должен держать шелл (если служба включена)
fn services(y: &Sty, problems: &mut u32) {
    let set = crate::config::Settings::load();
    sec(y, &crate::tf!("службы", "services", "serviços"));
    if let Ok(c) = zbus::blocking::Connection::session() {
        for (name, ru, en, want) in [
            ("org.freedesktop.Notifications", "уведомления", "notifications", set.agent_notif.then_some("nemo-shell")),
            ("org.kde.StatusNotifierWatcher", "трей", "tray", set.agent_tray.then_some("nemo-shell")),
            ("org.freedesktop.portal.Desktop", "порталы", "portals", None),
        ] {
            let label = crate::i18n::select(ru, en);
            match owner(&c, name) {
                Some(who) if want.map(|w| w == who).unwrap_or(true) => line(y, &y.ok("✓"), label, &who),
                Some(who) => line(y, &y.warn("!"), label, &crate::tf!("держит {}, а не шелл", "owned by {}, not the shell", "controlado por {}, não pelo shell", who)),
                None if want.is_none() && activatable(&c, name) => line(y, &y.ok("✓"), label, &crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda")),
                // шелла нет в этом сеансе (ssh, консоль): это не поломка, а другой сеанс
                None if want.is_some() && !shell_pids().iter().any(|p| *p != std::process::id()) => {
                    line(y, &y.dim("·"), label, &crate::tf!("шелл не запущен в этом сеансе", "the shell is not running in this session", "o shell não está rodando nesta sessão"));
                }
                None => {
                    *problems += 1;
                    line(y, &y.bad("✕"), label, &crate::tf!("никто не держит {}", "nobody owns {}", "ninguém controla {}", name));
                }
            }
        }
        let yp = "org.freedesktop.impl.portal.desktop.nemo";
        let run = !pids("nemo-files", "--portal").is_empty();
        if run || activatable(&c, yp) {
            line(y, &y.ok("✓"), &crate::tf!("портал nemo-files", "nemo-files portal", "portal nemo-files"), &if run { crate::tf!("работает", "running", "em execução") } else { crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda") });
        } else if !crate::proc::have("nemo-files") {
            // nemo-files не выбран при установке: диалоги выбора файлов — от GTK или KDE
            line(y, &y.dim("·"), &crate::tf!("портал nemo-files", "nemo-files portal", "portal nemo-files"), &crate::tf!("nemo-files не установлен: диалоги — от GTK/KDE", "nemo-files not installed: dialogs come from GTK/KDE", "nemo-files não instalado: diálogos do GTK/KDE"));
        } else {
            *problems += 1;
            line(y, &y.bad("✕"), &crate::tf!("портал nemo-files", "nemo-files portal", "portal nemo-files"), &crate::tf!("не установлен: install.sh (шаг «файлы»)", "not installed: install.sh (the «files» step)", "não instalado: install.sh (etapa «arquivos»)"));
        }
    } else {
        *problems += 1;
        line(y, &y.bad("✕"), &crate::tf!("сессионная шина", "session bus", "barramento de sessão"), &crate::tf!("нет", "missing", "ausente"));
    }
    if let Some(c) = crate::net::system() {
        for (name, ru, en) in [
            ("org.freedesktop.PolicyKit1", "polkit", "polkit"),
            ("org.freedesktop.NetworkManager", "сеть", "network"),
            ("net.hadess.PowerProfiles", "профили питания", "power profiles"),
            ("org.bluez", "bluetooth", "bluetooth"),
        ] {
            let label = crate::i18n::select(ru, en);
            match owner(&c, name) {
                Some(who) => line(y, &y.ok("✓"), label, &who),
                None if activatable(&c, name) => line(y, &y.ok("✓"), label, &crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda")),
                None => line(y, &y.dim("·"), label, &crate::tf!("нет (то, что от неё, в баре скрыто)", "absent (what needs it is hidden)", "ausente (as funções que dependem dele ficam ocultas)")),
            }
        }
    }
    if !which("nemo-agents") {
        line(y, &y.dim("·"), "nemo-agents", &crate::tf!("нет: окон пароля polkit и автоподключения нет — это часть шелла, вернёт ./install.sh", "missing: no polkit password window and no automount; it is part of the shell, ./install.sh brings it back", "ausente: sem janela de senha do polkit e sem montagem automática; faz parte do shell, o ./install.sh traz de volta"));
    }
}

/// путь программы из PATH
fn path_of(c: &str) -> Option<std::path::PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(c)).find(|p| p.is_file())
}

/// собственные части Nemo: команда `nemo`, fish для kitty, место по часовому поясу, файл экрана входа.
/// Только предупреждения: ничего из этого не мешает работать, но подсказывает, что не договорено
fn nemo_parts(y: &Sty) {
    sec(y, "Nemo");
    // команда nemo: наша ссылка, чужая программа с тем же именем (файловый менеджер Cinnamon) или нет вовсе
    let me = std::fs::canonicalize(nemo_px::paths::self_exe()).ok();
    match path_of("nemo") {
        Some(p) if std::fs::canonicalize(&p).ok() == me => line(y, &y.ok("✓"), "nemo", &crate::tf!("команда: {}", "the command: {}", "o comando: {}", p.display())),
        Some(p) => line(y, &y.warn("·"), "nemo", &crate::tf!("это другая программа ({}): команда шелла — nemo", "another program owns the name ({}): the shell's command is nemo", "outro programa usa o nome ({}): o comando do shell é nemo", p.display())),
        None => line(y, &y.warn("·"), "nemo", &crate::tf!("нет ссылки: ln -s nemo-shell ~/.local/bin/nemo", "no link: ln -s nemo-shell ~/.local/bin/nemo", "sem link: ln -s nemo-shell ~/.local/bin/nemo")),
    }
    // fish: kitty запускает его ради подсказок, если он стоит и включён
    let conf = std::fs::read_to_string(crate::config::config_dir().join("kitty/nemo-shell.conf")).unwrap_or_default();
    if !which("fish") {
        line(y, &y.dim("·"), "fish", &crate::tf!("нет: подсказок команд в kitty не будет", "missing: no command suggestions in kitty", "ausente: sem sugestões de comandos no kitty"));
    } else if conf.lines().any(|l| l.trim() == "shell fish") {
        line(y, &y.ok("✓"), "fish", &crate::tf!("kitty запускает fish", "kitty starts fish", "o kitty abre o fish"));
    } else {
        line(y, &y.warn("·"), "fish", &crate::tf!("стоит, но kitty его не запускает (терминал → подсказки как в fish)", "installed, but kitty does not start it (settings → fonts → terminal)", "instalado, mas o kitty não o abre (configurações → fontes → terminal)"));
    }
    // место: часовой пояс называет город
    match (crate::locate::tz_id(), crate::locate::cached()) {
        (Some(tz), Some((la, lo, name))) => line(y, &y.ok("✓"), &crate::tf!("место", "place", "lugar"), &format!("{tz} → {name} ({la:.2}, {lo:.2})")),
        (Some(tz), None) => line(y, &y.dim("·"), &crate::tf!("место", "place", "lugar"), &crate::tf!("{}: город ещё не определён (нужен погодный виджет или ночной свет в режиме auto)", "{}: no city resolved yet (the weather widget or night light on auto asks)", "{}: cidade ainda não resolvida (o widget de clima ou a luz noturna em auto pergunta)", tz)),
        (None, _) => line(y, &y.dim("·"), &crate::tf!("место", "place", "lugar"), &crate::tf!("часовой пояс системы не называет город", "the system time zone names no city", "o fuso horário do sistema não indica uma cidade")),
    }
    // экран входа: файл вида должен нести часы и ночной свет
    if crate::login::installed() {
        let look = std::fs::read_to_string(crate::login::dir().join("look.json")).unwrap_or_default();
        if look.contains("\"clock12\"") && look.contains("\"nightOn\"") {
            line(y, &y.ok("✓"), &crate::tf!("экран входа", "login screen", "tela de login"), &crate::tf!("часы и ночной свет — как на столе", "clock and night light follow the desktop", "relógio e luz noturna seguem a área de trabalho"));
        } else {
            line(y, &y.warn("·"), &crate::tf!("экран входа", "login screen", "tela de login"), &crate::tf!("файл вида без часов и ночного света: nemo login sync (и свежий экран входа)", "its look file lacks the clock and night light: nemo login sync (and a current login screen)", "o arquivo de aparência não tem relógio nem luz noturna: nemo login sync (e uma tela de login atual)"));
        }
    }
}

/// every check, in order, into `problems` (the count); printed or collected, see `line`
fn gather(y: &Sty, problems: &mut u32) {
    sec(y, &crate::tf!("программы", "programs", "programas"));
    for (c, ru, en, req) in DEPS {
        let what = crate::i18n::select(ru, en);
        if which(c) {
            line(y, &y.ok("✓"), c, what);
        } else if *req {
            *problems += 1;
            line(y, &y.bad("✕"), c, &crate::tf!("нужен: {}", "required: {}", "necessário: {}", what));
        } else {
            line(y, &y.warn("·"), c, &crate::tf!("нет — не будет: {}", "missing, no {}", "ausente, sem {}", what));
        }
    }
    services(y, problems);
    nemo_parts(y);
    // новым функциям не хватает пакетов (установщик записал, обновление без sudo не поставило)
    if let Some(n) = crate::need::load() {
        sec(y, &crate::tf!("не поставлено из выбранного при установке", "not installed of what the install chose", "não instalado do que a instalação escolheu"));
        line(y, &y.warn("·"), &n.what(), "");
        fix(y, &n.line());
    }
    sec(y, &crate::tf!("настройки", "config", "configuração"));
    let (bad, unknown) = crate::config::Settings::problems(&crate::cli::file_json());
    if bad.is_empty() && unknown.is_empty() {
        line(y, &y.ok("✓"), "shell.json", &crate::config::settings_path().display().to_string());
    }
    for k in &bad {
        *problems += 1;
        line(y, &y.bad("✕"), k, &crate::tf!("негодное значение, взято по умолчанию", "bad value, default used", "valor inválido; usando o padrão"));
    }
    for k in &unknown {
        line(y, &y.warn("·"), k, &crate::tf!("неизвестный ключ, пропущен", "unknown key, ignored", "chave desconhecida, ignorada"));
    }
    if which("niri") {
        let cfg = crate::niricfg::config_path();
        let name = nemo_px::paths::pretty(&cfg);
        let ok = std::process::Command::new("niri").arg("validate").arg("-c").arg(&cfg).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        if ok {
            line(y, &y.ok("✓"), &name, &crate::tf!("проходит проверку", "validates", "válido"));
        } else {
            *problems += 1;
            line(y, &y.bad("✕"), &name, &crate::tf!("не проходит: niri validate", "fails: niri validate", "falhou: niri validate"));
        }
        // клавиши, правила и вид nemo приходят в niri одной строкой include
        if crate::niricfg::status().connected {
            line(y, &y.ok("✓"), "nemo ↔ niri", &crate::tf!("часть nemo подключена", "nemo's part is connected", "a parte do nemo está conectada"));
        } else {
            *problems += 1;
            line(y, &y.warn("·"), "nemo ↔ niri", &crate::tf!("не подключён: nemo niri connect (клавиш шелла пока нет)", "not connected: nemo niri connect (the shell's keys are missing)", "não conectado: nemo niri connect (faltam os atalhos do shell)"));
        }
    }
    login(y);
    // слабая или виртуальная машина: эффекты съедают её, лёгкий режим их снимает
    if let Some(why) = crate::lite::reason() {
        let set = crate::config::Settings::load();
        sec(y, &crate::tf!("машина", "machine", "máquina"));
        let note = if set.lite { crate::tf!("лёгкий режим включён", "lite mode is on", "o modo leve está ativado") } else { crate::tf!("включи лёгкий режим: nemo config set lite true (настройки → вид)", "turn on lite mode: nemo config set lite true (settings → look)", "ative o modo leve: nemo config set lite true (configurações → visual)") };
        line(y, &if set.lite { y.ok("✓") } else { y.warn("·") }, &why, &note);
    }
    // кеш сборки лежит на диске, пока его не уберут: не проблема, но гигабайты стоит показать
    let cache = crate::clean::total();
    if cache >= 100 << 20 {
        sec(y, &crate::tf!("диск", "disk", "disco"));
        line(y, &y.dim("·"), &crate::tf!("кеш сборки", "build cache", "cache de compilação"), &crate::tf!("{} — nemo clean убирает (нужен только следующей сборке)", "{}: nemo clean removes it (only the next build needs it)", "{}: nemo clean remove (necessário apenas na próxima compilação)", crate::clean::human(cache)));
    }
    snapshots(y);
}

pub fn run(y: &Sty) -> i32 {
    let mut problems = 0u32;
    gather(y, &mut problems);
    println!("   {}", y.dim(&crate::tf!("игры: nemo doctor games", "games: nemo doctor games", "jogos: nemo doctor games")));
    println!();
    if problems == 0 {
        println!(" {} {}\n", y.ok("✓"), crate::tf!("всё в порядке", "all good", "tudo certo"));
        0
    } else {
        println!(" {} {}\n", y.warn("!"), crate::tf!("проблем: {}", "problems: {}", "problemas: {}", problems));
        1
    }
}

pub fn status(y: &Sty) {
    sec(y, &crate::tf!("работает", "running", "em execução"));
    match shell_pids().into_iter().find(|p| *p != std::process::id()) {
        Some(pid) => line(y, &y.ok("✓"), "nemo-shell", &crate::tf!("pid {}, {:.1} МБ", "pid {}, {:.1} MB", "pid {}, {:.1} MB", pid, pss_mb(pid))),
        None => line(y, &y.bad("✕"), "nemo-shell", &crate::tf!("не запущен", "not running", "fora de execução")),
    }
    match pids("nemo-files", "--portal").first() {
        Some(pid) => line(y, &y.ok("✓"), &crate::tf!("портал файлов", "file portal", "portal de arquivos"), &crate::tf!("pid {}, {:.1} МБ", "pid {}, {:.1} MB", "pid {}, {:.1} MB", pid, pss_mb(*pid))),
        None => line(y, &y.dim("·"), &crate::tf!("портал файлов", "file portal", "portal de arquivos"), &crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda")),
    }
    let lvl = crate::niri::fork_level();
    let nv = std::process::Command::new("niri").arg("--version").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if std::env::var_os("NIRI_SOCKET").is_some() {
        line(y, &y.ok("✓"), "niri", &if lvl > 0 { crate::tf!("{} (nemo-niri, уровень {})", "{} (nemo-niri, level {})", "{} (nemo-niri, nível {})", nv, lvl) } else { nv });
    } else {
        line(y, &y.dim("·"), "niri", &crate::tf!("не в сеансе niri", "not in a niri session", "fora de uma sessão niri"));
    }
    if crate::niri::game_focused() {
        line(y, &y.acc("▪"), &crate::tf!("игра", "game", "jogo"), &crate::tf!("в фокусе — шелл не перезапускается", "has focus: the shell will not restart", "está em foco: o shell não será reiniciado"));
    }
    let u = crate::update::installed();
    let last = crate::update::last();
    let upd = match last {
        Some(i) if !i.err.is_empty() => y.warn(&i.err),
        Some(i) if i.available => y.acc(&crate::tf!("доступно {} (nemo update)", "{} available (nemo update)", "{} disponível (nemo update)", i.latest)),
        Some(i) if i.reference.is_empty() => crate::tf!("выпусков ещё нет", "no releases yet", "ainda sem versões publicadas"),
        Some(_) => crate::tf!("свежее", "up to date", "atualizado"),
        None => crate::tf!("не проверялось", "never checked", "nunca verificado"),
    };
    line(y, &y.ok("✓"), &crate::tf!("версия", "version", "versão"), &format!("{}  ·  {upd}", if u.version.is_empty() { env!("CARGO_PKG_VERSION") } else { &u.version }));
}

/// снимки системы: nemo сам откатывает только свои бинари (nemo update rollback); всю систему
/// откатывают снимки btrfs (snapper, timeshift) или zfs — показать, есть ли они и как сделать
fn snapshots(y: &Sty) {
    let fs = std::process::Command::new("findmnt").args(["-no", "FSTYPE", "/"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if fs != "btrfs" && fs != "zfs" {
        return;
    }
    sec(y, &crate::tf!("снимки системы", "system snapshots", "instantâneos do sistema"));
    let tool = ["snapper", "timeshift", "zfs"].into_iter().find(|t| which(t));
    let (mark, note) = match tool {
        Some("snapper") => (y.ok("✓"), crate::tf!("перед большим обновлением: sudo snapper create -d 'before nemo update'", "before a big update: sudo snapper create -d 'before nemo update'", "antes de uma atualização grande: sudo snapper create -d 'before nemo update'")),
        Some("timeshift") => (y.ok("✓"), crate::tf!("перед большим обновлением: sudo timeshift --create --comments 'before nemo update'", "before a big update: sudo timeshift --create --comments 'before nemo update'", "antes de uma atualização grande: sudo timeshift --create --comments 'before nemo update'")),
        Some(_) => (y.ok("✓"), crate::tf!("перед большим обновлением: sudo zfs snapshot <пул>/ROOT@nemo", "before a big update: sudo zfs snapshot <pool>/ROOT@nemo", "antes de uma atualização grande: sudo zfs snapshot <pool>/ROOT@nemo")),
        None => (y.dim("·"), crate::tf!("корень на {}, но нет snapper или timeshift: систему откатить нечем", "the root is {} but there is no snapper or timeshift: nothing rolls the system back", "a raiz é {}, mas não há snapper nem timeshift: não é possível reverter o sistema", fs)),
    };
    line(y, &mark, &fs, &note);
}

#[cfg(test)]
mod json_tests {
    use super::*;

    #[test]
    fn marks_become_status_words_with_or_without_colour() {
        assert_eq!(status_of("✓"), "ok");
        assert_eq!(status_of("\u{1b}[32m✓\u{1b}[0m"), "ok");
        assert_eq!(status_of("✕"), "bad");
        assert_eq!(status_of("!"), "warn");
        assert_eq!(status_of("·"), "note");
        assert_eq!(plain("\u{1b}[1mnemo update need --run\u{1b}[0m"), "nemo update need --run");
    }

    #[test]
    fn the_json_of_doctor_is_schema_1_and_keeps_every_row() {
        let secs = vec![Sec { title: "programs".into(), rows: vec![Row { status: "ok", name: "niri".into(), detail: "the compositor".into(), fix: String::new() }, Row { status: "bad", name: "setsid".into(), detail: "required".into(), fix: "sudo dnf install util-linux".into() }] }];
        let j = to_json(&secs, 1, 1234, "en");
        assert_eq!((j["schema"].as_u64(), j["at"].as_u64(), j["lang"].as_str(), j["problems"].as_u64()), (Some(1), Some(1234), Some("en"), Some(1)));
        assert_eq!(j["sections"][0]["title"], "programs");
        assert_eq!(j["sections"][0]["rows"][1]["fix"], "sudo dnf install util-linux");
        assert_eq!(j["sections"][0]["rows"][0]["status"], "ok");
    }

    #[test]
    fn rows_and_fixes_collect_in_order_and_a_fix_belongs_to_the_row_above() {
        let y = Sty::new(&crate::config::Settings::default());
        COLLECT.with(|c| *c.borrow_mut() = Some(vec![]));
        sec(&y, "one");
        line(&y, &y.ok("✓"), "a", "first");
        line(&y, &y.warn("·"), "b", "second");
        fix(&y, "run this");
        sec(&y, "two");
        line(&y, &y.bad("✕"), "c", "third");
        let v = COLLECT.with(|c| c.borrow_mut().take()).unwrap();
        assert_eq!(v.iter().map(|s| (s.title.as_str(), s.rows.len())).collect::<Vec<_>>(), [("one", 2), ("two", 1)]);
        assert_eq!((v[0].rows[1].status, v[0].rows[1].fix.as_str()), ("note", "run this"));
        assert!(v[0].rows[0].fix.is_empty());
        assert_eq!(v[1].rows[0].status, "bad");
        assert!(!collecting(), "the collector is off again, so the text mode prints");
    }
}
