// The health service: what is wrong on this machine, what it means, what to do. One list of findings that the command line
// (`nemo health`), the diagnostics page and, later, the bar indicator and the persistent alerts all read. A finding says
// what happened, why, and what to do (project rule 1). `evaluate` is pure (a probe in, findings out) so every rule is tested;
// `probe` is the only part that reads the machine.
// i18n: tf! (ru, en, pt)

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Sev {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub id: &'static str,
    pub sev: Sev,
    pub what: String,
    pub why: String,
    pub fix: String,
}

/// everything the rules look at; filled from the machine by `probe`, written by hand in the tests
#[derive(Default, Clone)]
pub struct Probe {
    pub gpu: Option<crate::gpu::Verdict>,
    pub asusctl: bool,
    pub gpu_eco_ok: bool,
    /// components of another release than the shell: (name, found)
    pub mismatched: Vec<(String, String)>,
    /// user units that failed
    pub failed_units: Vec<String>,
    /// the emptiest of / and $HOME, percent free
    pub disk_free: Option<u8>,
    /// battery capacity now against its design, percent
    pub battery_health: Option<u8>,
    /// the last update check said this (empty: fine)
    pub update_error: String,
    /// crashes of nemo-shell in the last day
    pub shell_crashes: u32,
    /// the shell started in safe mode (repeated panics): scripts are left out
    pub safe_mode: bool,
    /// a settings file the shell could not read was kept aside (cfgsnap): where
    pub broken_config: Option<String>,
    /// the compositor is not nemo-niri (tearing and the privacy curtain need it)
    pub plain_niri: bool,
}

pub fn evaluate(p: &Probe) -> Vec<Finding> {
    let mut v = vec![];
    if let Some(g) = &p.gpu {
        if let Some((bad, text)) = crate::gpu::message(g, p.asusctl, p.gpu_eco_ok) {
            if bad {
                v.push(Finding { id: "gpu", sev: Sev::Warning, what: crate::tf!("Видеокарта: есть проблема", "Graphics: there is a problem", "Placa de vídeo: há um problema"), why: text, fix: crate::tf!("nemo doctor games покажет, что делать", "nemo doctor games shows what to do", "nemo doctor games mostra o que fazer") });
            }
        }
    }
    if !p.mismatched.is_empty() {
        let names: Vec<String> = p.mismatched.iter().map(|(n, f)| format!("{n} {f}")).collect();
        v.push(Finding {
            id: "versions",
            sev: Sev::Warning,
            what: crate::tf!("Части Nemo разных выпусков", "Parts of Nemo are of different releases", "Partes do Nemo de versões diferentes"),
            why: crate::tf!("Обновление, видимо, не дошло до конца: {}", "An update seems not to have finished: {}", "Parece que uma atualização não terminou: {}", names.join(", ")),
            fix: "nemo update".into(),
        });
    }
    if !p.failed_units.is_empty() {
        v.push(Finding {
            id: "units",
            sev: Sev::Warning,
            what: crate::tf!("Сломались службы сеанса", "Session services failed", "Serviços da sessão falharam"),
            why: p.failed_units.join(", "),
            fix: "systemctl --user reset-failed; journalctl --user -u <name>".into(),
        });
    }
    if let Some(f) = p.disk_free {
        if f < 5 {
            v.push(Finding { id: "disk", sev: Sev::Error, what: crate::tf!("Почти нет места на диске", "The disk is almost full", "O disco está quase cheio"), why: crate::tf!("Свободно {}%: обновления и игры не поместятся", "{}% is free: updates and games will not fit", "{}% livre: atualizações e jogos não cabem", f), fix: crate::tf!("Освободите место: nemo clean", "Free some space: nemo clean", "Libere espaço: nemo clean") });
        } else if f < 10 {
            v.push(Finding { id: "disk", sev: Sev::Warning, what: crate::tf!("Мало места на диске", "The disk is getting full", "O disco está ficando cheio"), why: crate::tf!("Свободно {}%", "{}% is free", "{}% livre", f), fix: crate::tf!("Освободите место: nemo clean", "Free some space: nemo clean", "Libere espaço: nemo clean") });
        }
    }
    if let Some(h) = p.battery_health {
        if h < 60 {
            v.push(Finding { id: "battery", sev: Sev::Info, what: crate::tf!("Батарея изношена", "The battery is worn", "A bateria está desgastada"), why: crate::tf!("Ёмкость {}% от новой", "Capacity is {}% of new", "Capacidade é {}% da nova", h), fix: crate::tf!("Ограничение заряда до 80% замедляет износ", "A charge limit of 80% slows the wear", "Um limite de carga de 80% reduz o desgaste") });
        }
    }
    if !p.update_error.is_empty() {
        v.push(Finding { id: "update", sev: Sev::Warning, what: crate::tf!("Проверка обновлений не прошла", "The update check failed", "A verificação de atualizações falhou"), why: p.update_error.clone(), fix: "nemo update check".into() });
    }
    if p.shell_crashes > 0 {
        v.push(Finding {
            id: "crashes",
            sev: if p.shell_crashes >= 3 { Sev::Error } else { Sev::Warning },
            what: crate::tf!("Шелл падал за последние сутки", "The shell crashed in the last day", "O shell travou no último dia"),
            why: crate::tf!("Раз: {}", "Times: {}", "Vezes: {}", p.shell_crashes),
            fix: crate::tf!("nemo report соберёт всё для issue", "nemo report gathers everything for an issue", "nemo report reúne tudo para uma issue"),
        });
    }
    if p.safe_mode {
        v.push(Finding {
            id: "safe",
            sev: Sev::Error,
            what: crate::tf!("Шелл запущен в безопасном режиме", "The shell started in safe mode", "O shell iniciou em modo seguro"),
            why: crate::tf!("Он несколько раз подряд падал, поэтому ваши скрипты в баре и виджетах не запущены", "It crashed several times in a row, so your scripts in the bar and widgets are not running", "Ele travou várias vezes seguidas, então seus scripts na barra e nos widgets não estão rodando"),
            fix: crate::tf!("Найдите, что падает (nemo report), поправьте и перезапустите: nemo restart", "Find what crashes (nemo report), fix it and restart: nemo restart", "Descubra o que trava (nemo report), corrija e reinicie: nemo restart"),
        });
    }
    if let Some(path) = &p.broken_config {
        v.push(Finding {
            id: "config",
            sev: Sev::Warning,
            what: crate::tf!("Файл настроек был повреждён", "The settings file was damaged", "O arquivo de configurações estava danificado"),
            why: crate::tf!("Шелл не смог его прочитать, взял настройки по умолчанию, а повреждённый файл сохранил: {}", "The shell could not read it, used the defaults, and kept the damaged file: {}", "O shell não conseguiu lê-lo, usou os padrões e guardou o arquivo danificado: {}", path),
            fix: crate::tf!("Поправьте файл или вернитесь к снимку: nemo config restore last-good", "Repair the file or go back to a snapshot: nemo config restore last-good", "Corrija o arquivo ou volte a um snapshot: nemo config restore last-good"),
        });
    }
    if p.plain_niri {
        v.push(Finding { id: "niri", sev: Sev::Info, what: crate::tf!("niri не от Nemo", "niri is not the Nemo build", "O niri não é o do Nemo"), why: crate::tf!("Без nemo-niri не работают тиринг и занавес приватности", "Without nemo-niri tearing and the privacy curtain do not work", "Sem o nemo-niri, tearing e a cortina de privacidade não funcionam"), fix: "nemo niri".into() });
    }
    v.sort_by(|a, b| b.sev.cmp(&a.sev).then(a.id.cmp(b.id)));
    v
}

/// systemd writes «-» inside a name as \x2d: show the name the person knows
pub fn unit_name(raw: &str) -> String {
    let mut out = String::new();
    let b = raw.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() + 0 && b[i + 1] == b'x' {
            if let Ok(n) = u8::from_str_radix(&raw[i + 2..i + 4], 16) {
                out.push(n as char);
                i += 4;
                continue;
            }
        }
        out.push(b[i] as char);
        i += 1;
    }
    out
}

fn percent_free(path: &str) -> Option<u8> {
    // statvfs through libc: no program is run for this
    let c = std::ffi::CString::new(path).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 || s.f_blocks == 0 {
        return None;
    }
    Some((s.f_bavail as f64 * 100.0 / s.f_blocks as f64).round().clamp(0.0, 100.0) as u8)
}

/// reads the machine: nothing here changes anything
pub fn probe() -> Probe {
    let mut p = Probe::default();
    let gb = crate::gameboost::probe();
    p.gpu = Some(crate::gpu::verdict(&gb.gpu, None));
    p.asusctl = gb.asusctl;
    p.gpu_eco_ok = crate::config::Settings::load().game_gpu_eco_ok;
    for b in ["nemo-files", "nemo-view", "nemo-play", "nemo-shot", "nemo-agents", "nemo-greet"] {
        if let Some(v) = std::process::Command::new(b).arg("--version").output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().split_whitespace().last().unwrap_or("").to_string()) {
            if !crate::cmd::same_release(&v, env!("CARGO_PKG_VERSION")) {
                p.mismatched.push((b.to_string(), v));
            }
        }
    }
    if let Ok(o) = std::process::Command::new("systemctl").args(["--user", "--failed", "--no-legend", "--plain"]).output() {
        p.failed_units = String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.split_whitespace().next()).map(unit_name).collect();
    }
    let home = nemo_px::paths::home();
    p.disk_free = [percent_free("/"), percent_free(&home.to_string_lossy())].into_iter().flatten().min();
    p.battery_health = crate::sys::Sys::new().bat.and_then(|b| b.health);
    p.update_error = crate::update::last().map(|i| i.err).unwrap_or_default();
    p.shell_crashes = crashes_last_day().max(crate::crashlog::last_day());
    p.safe_mode = crate::crashlog::safe();
    p.broken_config = crate::cfgsnap::broken_files().first().map(|f| f.display().to_string());
    p.plain_niri = !std::process::Command::new("niri").arg("--version").output().map(|o| String::from_utf8_lossy(&o.stdout).contains("nemo")).unwrap_or(false);
    p
}

fn crashes_last_day() -> u32 {
    let Ok(o) = std::process::Command::new("coredumpctl").args(["list", "--no-legend", "--since", "-1d", "nemo-shell"]).output() else { return 0 };
    String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.trim().is_empty() && !l.contains("No coredumps")).count() as u32
}

pub fn cli(args: &[&str]) -> i32 {
    let findings = evaluate(&probe());
    if args.contains(&"--json") {
        let arr: Vec<serde_json::Value> = findings.iter().map(|f| serde_json::json!({ "id": f.id, "severity": format!("{:?}", f.sev).to_lowercase(), "what": f.what, "why": f.why, "fix": f.fix })).collect();
        println!("{}", serde_json::to_string_pretty(&arr).unwrap_or_default());
    } else if findings.is_empty() {
        println!("{}", crate::tf!("Всё в порядке: замечаний нет.", "All good: nothing to report.", "Tudo certo: nada a relatar."));
    } else {
        for f in &findings {
            let mark = match f.sev {
                Sev::Error => "✕",
                Sev::Warning => "!",
                Sev::Info => "·",
            };
            println!("{mark} {}", f.what);
            if !f.why.is_empty() {
                println!("    {}", f.why);
            }
            if !f.fix.is_empty() {
                println!("    → {}", f.fix);
            }
        }
    }
    if findings.iter().any(|f| f.sev >= Sev::Warning) {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(p: &Probe) -> Vec<&'static str> {
        evaluate(p).iter().map(|f| f.id).collect()
    }

    #[test]
    fn unit_names_are_shown_as_people_know_them() {
        assert_eq!(unit_name("app-picom@autostart.service"), "app-picom@autostart.service");
        assert_eq!(unit_name("app-light\\x2dlocker@autostart.service"), "app-light-locker@autostart.service");
    }

    #[test]
    fn a_healthy_machine_has_nothing_to_report() {
        assert!(evaluate(&Probe::default()).is_empty());
        assert!(evaluate(&Probe { disk_free: Some(60), battery_health: Some(95), ..Default::default() }).is_empty());
    }

    #[test]
    fn every_rule_fires_and_says_what_why_and_what_to_do() {
        let p = Probe {
            gpu: Some(crate::gpu::Verdict::NoDriver("nvidia")),
            mismatched: vec![("nemo-files".into(), "3.2.0".into())],
            failed_units: vec!["x.service".into()],
            disk_free: Some(3),
            battery_health: Some(40),
            update_error: "no route to host".into(),
            shell_crashes: 4,
            safe_mode: true,
            broken_config: Some("/x/broken-1.json".into()),
            plain_niri: true,
            ..Default::default()
        };
        let f = evaluate(&p);
        let got: Vec<&str> = f.iter().map(|x| x.id).collect();
        for id in ["gpu", "versions", "units", "disk", "battery", "update", "crashes", "niri", "safe", "config"] {
            assert!(got.contains(&id), "{id} missing in {got:?}");
        }
        for x in &f {
            assert!(!x.what.is_empty() && !x.fix.is_empty(), "{} needs a what and a fix", x.id);
        }
        // the worst first
        assert!(f[0].sev >= f[f.len() - 1].sev);
        assert_eq!(f.iter().find(|x| x.id == "disk").unwrap().sev, Sev::Error);
        assert_eq!(f.iter().find(|x| x.id == "crashes").unwrap().sev, Sev::Error);
    }

    #[test]
    fn thresholds_are_where_they_say() {
        assert_eq!(ids(&Probe { disk_free: Some(9), ..Default::default() }), vec!["disk"]);
        assert!(ids(&Probe { disk_free: Some(10), ..Default::default() }).is_empty());
        assert!(ids(&Probe { battery_health: Some(60), ..Default::default() }).is_empty());
        assert_eq!(evaluate(&Probe { shell_crashes: 1, ..Default::default() })[0].sev, Sev::Warning);
    }

    #[test]
    fn a_graphics_choice_the_person_made_is_not_a_problem() {
        let p = Probe { gpu: Some(crate::gpu::Verdict::OffByFirmware), asusctl: true, gpu_eco_ok: true, ..Default::default() };
        assert!(evaluate(&p).is_empty(), "Eco on purpose is a calm note, not a finding");
        let p = Probe { gpu_eco_ok: false, ..p };
        assert_eq!(ids(&p), vec!["gpu"]);
    }
}
