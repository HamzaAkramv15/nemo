// The table of why games fail. A rule looks at the game's log (and how long it lived and how it ended) and names the cause and what to try:
// an environment variable that often fixes it (the launcher then starts the game again with it), or advice for a person. A rule is data, so a
// new failure is one row and one test line.

/// what to do about a finding
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fix {
    /// start again with this variable set (and keep it if the game then runs)
    Env(&'static str, &'static str),
    /// nothing the launcher can try by itself: the message tells the person what to do
    Advice,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub id: &'static str,
    pub fix: Fix,
    /// the line of the log that matched ("" for a rule that looks at the ending only)
    pub evidence: String,
}

struct Rule {
    id: &'static str,
    /// the log line must contain ANY of these (lower case; matched against the lower-cased line)
    any: &'static [&'static str],
    /// and ALL of these
    all: &'static [&'static str],
    fix: Fix,
}

const RULES: &[Rule] = &[
    // Direct3D 11 on Vulkan could not start: the OpenGL translation (WineD3D) often still works
    Rule { id: "d3d11-device", any: &["failed to create d3d11 device", "dxvk: failed to create", "d3d11createdevice failed"], all: &[], fix: Fix::Env("PROTON_USE_WINED3D", "1") },
    // no usable Vulkan at all (the 32-bit loader missing is the usual reason): OpenGL still can run the game
    Rule { id: "vulkan-missing", any: &["failed to create vulkan instance", "vkcreateinstance failed", "vk_error_incompatible_driver", "vk_error_initialization_failed"], all: &[], fix: Fix::Env("PROTON_USE_WINED3D", "1") },
    // Direct3D 12 needs a stronger Vulkan device than the integrated card may offer
    Rule { id: "d3d12-device", any: &["failed to create d3d12 device", "d3d12createdevice failed", "vkd3d: failed to create"], all: &[], fix: Fix::Advice },
    // the kernel's NT synchronisation primitives did not work with this runner
    Rule { id: "ntsync", any: &["ntsync"], all: &["fail"], fix: Fix::Env("PROTON_USE_NTSYNC", "0") },
    // a Windows runtime library the game needs is not in the prefix
    Rule { id: "missing-dll", any: &["err:module:import_dll", "which is needed by"], all: &[], fix: Fix::Advice },
    // the prefix itself is broken
    Rule { id: "prefix-broken", any: &["could not load kernel32.dll", "wineserver: bad version", "wine: failed to open"], all: &[], fix: Fix::Advice },
    // no display for a Windows program: xwayland-satellite (or Xwayland) is not running
    Rule { id: "no-x-display", any: &["cannot open display", "failed to open display", "xcb_connect failed", "x11 connection", "wayland,x11 not available", "no available video device"], all: &[], fix: Fix::Advice },
    // OpenGL driver of the 32-bit side missing
    Rule { id: "gl-driver", any: &["libgl error: failed to load driver", "libgl error: no matching fbconfigs"], all: &[], fix: Fix::Advice },
    // too few memory maps (some games map thousands)
    Rule { id: "map-count", any: &["vm.max_map_count"], all: &[], fix: Fix::Advice },
    // anti-cheat that Linux does not run
    Rule { id: "anti-cheat", any: &["easyanticheat", "battleye", "eac_launcher"], all: &["fail"], fix: Fix::Advice },
    // the game itself crashed
    Rule { id: "crash", any: &["unhandled exception: page fault", "wine: unhandled page fault", "unhandled exception: unimplemented function", "segmentation fault"], all: &[], fix: Fix::Advice },
];

/// the findings for one run, most specific first, each id once. `code`: the exit code (None: killed by a signal); `secs`: how long it lived
pub fn diagnose(log: &str, code: Option<i32>, secs: f64) -> Vec<Finding> {
    let mut out: Vec<Finding> = vec![];
    for line in log.lines() {
        let low = line.to_lowercase();
        for r in RULES {
            if out.iter().any(|f| f.id == r.id) {
                continue;
            }
            if r.any.iter().any(|n| low.contains(n)) && r.all.iter().all(|n| low.contains(n)) {
                out.push(Finding { id: r.id, fix: r.fix.clone(), evidence: line.trim().chars().take(200).collect() });
            }
        }
    }
    let failed = code != Some(0);
    if failed && out.is_empty() && secs < 8.0 {
        out.push(Finding { id: "quick-exit", fix: Fix::Advice, evidence: String::new() });
    }
    if failed && code.is_none() && !out.iter().any(|f| f.id == "crash") {
        out.push(Finding { id: "killed", fix: Fix::Advice, evidence: String::new() });
    }
    out
}

/// the words for a finding: (ru, en, pt)
pub fn words(id: &str) -> (&'static str, &'static str, &'static str) {
    match id {
        "d3d11-device" => ("Direct3D 11 не запустился на Vulkan. Пробую OpenGL (WineD3D).", "Direct3D 11 could not start on Vulkan. Trying OpenGL (WineD3D).", "O Direct3D 11 não iniciou no Vulkan. Tentando OpenGL (WineD3D)."),
        "vulkan-missing" => ("Vulkan не найден или не работает (часто нет 32-битного загрузчика). Пробую OpenGL (WineD3D).", "Vulkan is missing or broken (often the 32-bit loader). Trying OpenGL (WineD3D).", "O Vulkan está ausente ou quebrado (geralmente falta o carregador de 32 bits). Tentando OpenGL (WineD3D)."),
        "d3d12-device" => ("Игре нужен Direct3D 12, а видеокарта его не потянула: выбери для игры дискретную карту.", "The game needs Direct3D 12 and the card could not do it: choose the dedicated card for this game.", "O jogo precisa de Direct3D 12 e a placa não conseguiu: escolha a placa dedicada para este jogo."),
        "ntsync" => ("ntsync не заработал с этим раннером. Пробую без него.", "ntsync did not work with this runner. Trying without it.", "O ntsync não funcionou com este runner. Tentando sem ele."),
        "missing-dll" => ("Игре не хватает библиотеки Windows (Visual C++ или .NET): поставь её в префикс игры (protontricks vcrun2022 / dotnet).", "The game is missing a Windows library (Visual C++ or .NET): install it in the game's prefix (protontricks vcrun2022 / dotnet).", "Falta uma biblioteca do Windows ao jogo (Visual C++ ou .NET): instale-a no prefixo do jogo (protontricks vcrun2022 / dotnet)."),
        "prefix-broken" => ("Префикс игры повреждён: переименуй его папку, и он создастся заново.", "The game's prefix is damaged: rename its folder and it is made again.", "O prefixo do jogo está danificado: renomeie a pasta dele e ele será criado de novo."),
        "no-x-display" => ("Windows-программе не нашлось X-дисплея: запусти xwayland-satellite.", "The Windows program found no X display: start xwayland-satellite.", "O programa do Windows não achou um display X: inicie o xwayland-satellite."),
        "gl-driver" => ("Нет 32-битного драйвера OpenGL: поставь 32-битный Mesa.", "The 32-bit OpenGL driver is missing: install 32-bit Mesa.", "Falta o driver OpenGL de 32 bits: instale o Mesa de 32 bits."),
        "map-count" => ("Мало memory maps: sudo sysctl -w vm.max_map_count=1048576.", "Too few memory maps: sudo sysctl -w vm.max_map_count=1048576.", "Poucos memory maps: sudo sysctl -w vm.max_map_count=1048576."),
        "anti-cheat" => ("Игра использует античит, который не работает в Linux: сетевая игра не запустится.", "The game uses an anti-cheat that does not run on Linux: online play will not start.", "O jogo usa um anticheat que não roda no Linux: o jogo online não inicia."),
        "crash" => ("Игра упала. Попробуй другой раннер Proton или посмотри журнал.", "The game crashed. Try another Proton runner or read the log.", "O jogo travou. Tente outro runner do Proton ou leia o log."),
        "quick-exit" => ("Игра закрылась сразу после запуска, а причины в журнале не видно: открой журнал.", "The game closed right after starting and the log shows no cause: read the log.", "O jogo fechou logo após iniciar e o log não mostra a causa: leia o log."),
        "killed" => ("Игру убил сигнал (часто — нехватка памяти).", "The game was killed by a signal (often out of memory).", "O jogo foi morto por um sinal (geralmente falta de memória)."),
        _ => ("", "", ""),
    }
}

/// the sentence in the language of the session (`lang`: a locale like "ru_RU.UTF-8", "pt_BR", "en_US")
pub fn text(id: &str, lang: &str) -> &'static str {
    let (ru, en, pt) = words(id);
    if lang.starts_with("ru") {
        ru
    } else if lang.starts_with("pt") {
        pt
    } else {
        en
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[Finding]) -> Vec<&'static str> {
        v.iter().map(|f| f.id).collect()
    }

    #[test]
    fn known_log_lines_name_their_cause_and_fix() {
        let f = diagnose("0024:err:vulkan:wine_vk_init Failed to create Vulkan instance, res=-9\nDXVK: Failed to create D3D11 device", Some(1), 2.0);
        assert_eq!(ids(&f), ["vulkan-missing", "d3d11-device"], "in the order the log says them");
    }

    #[test]
    fn each_rule_is_hit_by_its_line_and_gives_the_right_fix() {
        let cases: &[(&str, &str, Fix)] = &[
            ("DXVK: Failed to create D3D11 device", "d3d11-device", Fix::Env("PROTON_USE_WINED3D", "1")),
            ("vkCreateInstance failed: VK_ERROR_INCOMPATIBLE_DRIVER", "vulkan-missing", Fix::Env("PROTON_USE_WINED3D", "1")),
            ("vkd3d: Failed to create Vulkan device", "d3d12-device", Fix::Advice),
            ("wineserver: ntsync failed to initialise", "ntsync", Fix::Env("PROTON_USE_NTSYNC", "0")),
            ("err:module:import_dll Library MSVCP140.dll (which is needed by L\"C:\\\\game.exe\") not found", "missing-dll", Fix::Advice),
            ("wine: could not load kernel32.dll, status c0000135", "prefix-broken", Fix::Advice),
            ("Error: cannot open display: :0", "no-x-display", Fix::Advice),
            ("error: wayland,x11 not available", "no-x-display", Fix::Advice),
            ("libGL error: failed to load driver: swrast", "gl-driver", Fix::Advice),
            ("mmap failed, check vm.max_map_count", "map-count", Fix::Advice),
            ("EasyAntiCheat: failed to start", "anti-cheat", Fix::Advice),
            ("wine: Unhandled page fault on read access to 0x0", "crash", Fix::Advice),
        ];
        for (line, id, fix) in cases {
            let f = diagnose(line, Some(1), 30.0);
            assert_eq!(f.len(), 1, "{line}: {f:?}");
            assert_eq!((f[0].id, &f[0].fix), (*id, fix), "{line}");
            assert!(f[0].evidence.contains(line.split_whitespace().next().unwrap()), "the evidence is the line");
            assert!(!words(id).1.is_empty(), "{id} has words");
        }
    }

    #[test]
    fn an_id_is_reported_once_and_a_clean_run_has_no_findings() {
        let f = diagnose("DXVK: Failed to create D3D11 device\nDXVK: Failed to create D3D11 device\nDXVK: Failed to create D3D11 device", Some(1), 5.0);
        assert_eq!(f.len(), 1);
        assert!(diagnose("all fine\nloading", Some(0), 600.0).is_empty());
        // a game closed by the person after hours is not a failure; exit code 0 with a scary word in the log is not one either
        assert!(diagnose("ntsync: failed to open /dev/ntsync, falling back", Some(0), 3.0).iter().all(|f| f.id == "ntsync"));
    }

    #[test]
    fn an_unexplained_quick_death_and_a_signal_are_named() {
        assert_eq!(ids(&diagnose("", Some(1), 1.0)), ["quick-exit"]);
        assert!(diagnose("", Some(1), 120.0).is_empty(), "a game that ran two minutes and exited with an error has no 'closed at once' finding");
        assert_eq!(ids(&diagnose("", None, 50.0)), ["killed"]);
    }

    #[test]
    fn words_come_in_three_languages() {
        for r in RULES {
            let (ru, en, pt) = words(r.id);
            assert!(!ru.is_empty() && !en.is_empty() && !pt.is_empty(), "{}", r.id);
        }
        assert_eq!(text("ntsync", "ru_RU.UTF-8"), words("ntsync").0);
        assert_eq!(text("ntsync", "pt_BR"), words("ntsync").2);
        assert_eq!(text("ntsync", "C"), words("ntsync").1);
        assert_eq!(text("nope", "en"), "");
    }
}
