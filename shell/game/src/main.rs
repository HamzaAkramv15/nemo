// nemo-game: the game list and the launcher.
//   nemo-game list                       the games on the list
//   nemo-game scan                       add the games of Steam's library to the list
//   nemo-game add NAME PROGRAM [--windows|--native]   add a program (default: by its ending: .exe is Windows)
//   nemo-game info ID                    the game's file, the variables it would start with, what is missing
//   nemo-game run ID                     start it (a failure with a known cause is retried with the fix and the fix is kept)
//   nemo-game wrap -- COMMAND…           Steam's launch option: `nemo-game wrap %command%` (the card, the fixes, the log, the retry)
//   nemo-game open FILE.exe              run a Windows program through Proton (what double-clicking it in the file manager does)
//   nemo-game register                   make Windows programs open with it from the file manager and the browser
//   nemo-game prepare                    fetch the Proton-GE runner once (checksum-checked) if there is none
//   nemo-game diagnose LOGFILE           what the table of failures says about a log
// The log of each game is ~/.local/state/nemo/games/ID.log.

use nemo_game::{env_for, launch, registry, rules, run_with_retry, slug, Game, Kind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

fn lang() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default()
}

fn on_path(p: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|v| std::env::split_paths(&v).any(|d| d.join(p).is_file()))
}

fn log_of(id: &str) -> PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/state"));
    state.join("nemo/games").join(format!("{id}.log"))
}

fn show_findings(f: &[rules::Finding]) {
    let l = lang();
    for x in f {
        eprintln!("nemo-game: {}", rules::text(x.id, &l));
        if !x.evidence.is_empty() {
            eprintln!("           › {}", x.evidence);
        }
    }
}

/// run `argv` as the game `g`: the card, the fixes, a log, the retry; remembers the variables that made a failed start work
fn start(mut g: Game, argv: Vec<String>, extra: Vec<(String, String)>, cwd: Option<&Path>) -> ExitCode {
    let report = nemo_gpu::scan(Path::new("/"));
    let sw = nemo_gpu::switcheroo();
    let mut env = env_for(&g, &report, sw.as_deref());
    for (k, v) in extra {
        env.retain(|(x, _)| *x != k);
        env.push((k, v));
    }
    let log = log_of(&g.id);
    match run_with_retry(&argv, &env, cwd, &log, Duration::from_secs(25), 2) {
        Ok(o) => {
            if o.code == Some(0) && !o.added.is_empty() {
                for (k, v) in &o.added {
                    g.fixes.insert(k.clone(), v.clone());
                }
                if g.save(&home()).is_ok() {
                    eprintln!("nemo-game: it started with {} — kept for the next start", o.added.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" "));
                }
            } else if o.code != Some(0) {
                show_findings(&o.findings);
                eprintln!("nemo-game: the log: {}", o.log.display());
                // the desktop too: from the launcher or a shortcut nobody reads a terminal
                nemo_game::notify::failed(&g.name, &o.findings, &lang(), &o.log.to_string_lossy());
            }
            ExitCode::from(o.code.unwrap_or(1).clamp(0, 255) as u8)
        }
        Err(e) => {
            eprintln!("nemo-game: could not start {}: {e}", argv[0]);
            ExitCode::from(127)
        }
    }
}

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let h = home();
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["list"] => {
            for g in registry::load_all(&h) {
                println!("{:<28}{:<8}{}", g.id, format!("{:?}", g.kind).to_lowercase(), g.name);
            }
            ExitCode::SUCCESS
        }
        ["scan"] => {
            let mut n = 0;
            for g in registry::scan_steam(&h) {
                if registry::find(&h, &g.id).is_none() && g.save(&h).is_ok() {
                    n += 1;
                    println!("added {}", g.name);
                }
            }
            println!("{n} new game(s) from Steam");
            ExitCode::SUCCESS
        }
        ["add", name, exe, rest @ ..] => {
            let kind = if rest.contains(&"--native") { Kind::Native } else if rest.contains(&"--windows") || exe.to_lowercase().ends_with(".exe") { Kind::Windows } else { Kind::Native };
            let mut g = Game::new(name, kind);
            if g.id.is_empty() {
                eprintln!("nemo-game: the name needs letters or digits");
                return ExitCode::from(2);
            }
            g.exe = Some(PathBuf::from(exe));
            match g.save(&h) {
                Ok(()) => {
                    println!("added {} ({})", g.name, g.id);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("nemo-game: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["info", id] => {
            let Some(g) = registry::find(&h, id) else { eprintln!("nemo-game: no game {id}"); return ExitCode::from(1) };
            println!("{}", serde_json::to_string_pretty(&g).unwrap_or_default());
            let r = nemo_gpu::scan(Path::new("/"));
            let sw = nemo_gpu::switcheroo();
            println!("starts with:");
            for (k, v) in env_for(&g, &r, sw.as_deref()) {
                println!("  {k}={v}");
            }
            match launch::command_for(&g, &h, &on_path) {
                Ok((argv, e)) => println!("command: {}{}", e.iter().map(|(k, v)| format!("{k}={v} ")).collect::<String>(), argv.join(" ")),
                Err(why) => println!("cannot start: {why}"),
            }
            ExitCode::SUCCESS
        }
        ["run", id] => {
            let Some(g) = registry::find(&h, id) else { eprintln!("nemo-game: no game {id}"); return ExitCode::from(1) };
            match launch::command_for(&g, &h, &on_path) {
                Ok((argv, extra)) => {
                    let cwd = g.exe.as_ref().and_then(|e| e.parent()).map(Path::to_path_buf);
                    start(g, argv, extra, cwd.as_deref())
                }
                Err(why) => {
                    eprintln!("nemo-game: {} cannot start: {why}", g.name);
                    nemo_game::notify::cannot_start(&g.name, &why);
                    ExitCode::from(1)
                }
            }
        }
        // Steam's launch option: `nemo-game wrap %command%`; Steam sets SteamAppId for the game it starts
        ["wrap", "--", cmd @ ..] | ["wrap", cmd @ ..] if !cmd.is_empty() => {
            let appid: Option<u64> = std::env::var("SteamAppId").ok().and_then(|v| v.parse().ok());
            let g = appid
                .and_then(|id| registry::scan_steam(&h).into_iter().find(|g| g.appid == Some(id)))
                .map(|s| registry::find(&h, &s.id).unwrap_or(s))
                .unwrap_or_else(|| Game { id: format!("wrapped-{}", slug(cmd[0]).chars().take(24).collect::<String>()), name: cmd[0].to_string(), kind: Kind::Native, ..Game::default() });
            start(g, cmd.iter().map(|s| s.to_string()).collect(), vec![], None)
        }
        // a Windows program that is not on the list: the shared prefix, no entry written
        ["open", file] => {
            let exe = match Path::new(file).canonicalize() {
                Ok(p) if p.is_file() => p,
                _ => {
                    eprintln!("nemo-game: {file} is not a file");
                    nemo_game::notify::cannot_start(file, "this is not a file");
                    return ExitCode::from(1);
                }
            };
            let stem = exe.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let mut g = registry::scan_listed(&h, &exe).unwrap_or_else(|| Game::new(&stem, Kind::Windows));
            g.kind = Kind::Windows;
            g.exe = Some(exe.clone());
            if g.id.is_empty() {
                g.id = "program".into();
            }
            match launch::command_for(&g, &h, &on_path) {
                Ok((argv, mut extra)) => {
                    // a program that was never added shares one prefix: a prefix per double-click would fill the disk
                    if registry::find(&h, &g.id).is_none() {
                        extra.retain(|(k, _)| k != "WINEPREFIX");
                        extra.push(("WINEPREFIX".into(), h.join(".local/share/nemo/prefixes/default").to_string_lossy().to_string()));
                    }
                    start(g, argv, extra, exe.parent())
                }
                Err(why) => {
                    eprintln!("nemo-game: {} cannot start: {why}", exe.display());
                    nemo_game::notify::cannot_start(&stem, &why);
                    ExitCode::from(1)
                }
            }
        }
        // started with no file (from a menu): there is nothing to run, say how it is meant to be used
        ["open"] => {
            eprintln!("nemo-game: open a Windows program from the file manager (double-click the .exe) or: nemo-game open FILE.exe");
            nemo_game::notify::cannot_start("Windows program", "open a .exe from the file manager: double-click it");
            ExitCode::from(2)
        }
        ["register"] => match launch::register(&h) {
            Ok(n) => {
                println!("{n} file type(s) now open with nemo-game");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("nemo-game: {e}");
                ExitCode::from(1)
            }
        },
        ["prepare"] => {
            let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| h.join(".cache"));
            match nemo_game::runner::prepare(&h.join(".local/share/nemo/runners"), &cache.join("nemo/game-download")) {
                Ok(p) => {
                    println!("runner ready: {}", p.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("nemo-game: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["diagnose", file] => {
            let log = std::fs::read_to_string(file).unwrap_or_default();
            let f = rules::diagnose(&log, Some(1), 1000.0);
            if f.is_empty() {
                println!("nothing known in this log");
            }
            show_findings(&f);
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: nemo-game list | scan | add NAME PROGRAM [--windows|--native] | info ID | run ID | wrap -- COMMAND… | diagnose LOGFILE");
            ExitCode::from(2)
        }
    }
}
