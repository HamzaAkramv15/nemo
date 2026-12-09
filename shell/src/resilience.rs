// `neri resilience`: how the desktop has been holding up: the shell's exits and panics, safe mode, the configuration snapshots, the last start time. The
// same facts the health service reads, as one list a person (or the monitor, with --json) can look at. Reading only: restoring a snapshot is
// `neri config restore`, which the monitor asks for with a confirmation that names what changes.
// i18n: tf!

use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    pub at: u64,
    pub code: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panic {
    pub at: u64,
    pub message: String,
}

/// `<unix time> <status>` lines of niri's start loop; the last `limit`, newest first. A line that is not that is skipped.
pub fn parse_exits(log: &str, limit: usize) -> Vec<Exit> {
    let mut v: Vec<Exit> = log
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            Some(Exit { at: it.next()?.parse().ok()?, code: it.next()?.parse().ok()? })
        })
        .collect();
    v.reverse();
    v.truncate(limit);
    v
}

/// `<unix time>\t<message>` lines of the panic log; the last `limit`, newest first
pub fn parse_panics(log: &str, limit: usize) -> Vec<Panic> {
    let mut v: Vec<Panic> = log
        .lines()
        .filter_map(|l| {
            let (t, m) = l.split_once('\t')?;
            Some(Panic { at: t.parse().ok()?, message: m.chars().take(300).collect() })
        })
        .collect();
    v.reverse();
    v.truncate(limit);
    v
}

/// everything as data (schema 1). `snapshots`: (unix time, reason) newest first
#[allow(clippy::too_many_arguments)]
pub fn to_json(at: u64, safe: bool, startup_ms: Option<u64>, exits: &[Exit], panics: &[Panic], snapshots: &[(u64, String)], last_good: bool, broken: &[String], session_units: &str) -> serde_json::Value {
    serde_json::json!({
        "schema": 1,
        "at": at,
        "safe_mode": safe,
        "startup_ms": startup_ms,
        "exits": exits.iter().map(|e| serde_json::json!({ "at": e.at, "code": e.code, "clean": e.code == 0 })).collect::<Vec<_>>(),
        "panics": panics.iter().map(|p| serde_json::json!({ "at": p.at, "message": p.message })).collect::<Vec<_>>(),
        "snapshots": snapshots.iter().enumerate().map(|(i, (t, r))| serde_json::json!({ "n": i + 1, "at": t, "reason": r })).collect::<Vec<_>>(),
        "last_good": last_good,
        "broken_files": broken,
        "session_units": session_units,
    })
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

/// the state of the opt-in systemd unit: "not installed" | active | inactive | failed …
fn units() -> String {
    let o = std::process::Command::new("systemctl").args(["--user", "is-active", "neri-shell.service"]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    let s = o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if s.is_empty() || s == "unknown" {
        "not installed".into()
    } else {
        s
    }
}

pub fn cli(args: &[&str]) -> i32 {
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let exits = parse_exits(&read(&crate::crashlog::exits_path()), 50);
    let panics = parse_panics(&read(&crate::crashlog::path()), 50);
    let snaps: Vec<(u64, String)> = crate::cfgsnap::list_in(&crate::cfgsnap::dir()).into_iter().map(|(t, r, _)| (t, r)).collect();
    let startup = read(&neri_px::paths::cache_dir().join("neri/startup-ms")).trim().parse::<u64>().ok();
    let broken: Vec<String> = crate::cfgsnap::broken_files().iter().map(|p| p.display().to_string()).collect();
    let last_good = crate::cfgsnap::last_good_path().exists();
    let safe = crate::crashlog::safe_marker();
    let u = units();
    if args.contains(&"--json") {
        println!("{}", serde_json::to_string_pretty(&to_json(at, safe, startup, &exits, &panics, &snaps, last_good, &broken, &u)).unwrap_or_default());
        return 0;
    }
    let when = |t: u64| {
        let tm = neri_px::time::local_tm(t as i64);
        format!("{:04}-{:02}-{:02} {:02}:{:02}", tm.year, tm.mon, tm.day, tm.hour, tm.min)
    };
    println!("{}: {}", crate::tf!("безопасный режим", "safe mode", "modo seguro"), if safe { crate::tf!("включён", "on", "ligado") } else { crate::tf!("нет", "no", "não") });
    if let Some(ms) = startup {
        println!("{}: {} ms", crate::tf!("последний запуск", "last start", "última inicialização"), ms);
    }
    println!("{}: {u}", crate::tf!("служба systemd", "systemd unit", "unidade systemd"));
    println!("{}: {}", crate::tf!("плохих выходов шелла", "bad shell exits", "saídas ruins do shell"), exits.iter().filter(|e| e.code != 0).count());
    for e in exits.iter().take(5) {
        println!("  {}  {}", when(e.at), if e.code == 0 { crate::tf!("выход", "quit", "saiu") } else { format!("exit {}", e.code) });
    }
    for p in panics.iter().take(5) {
        println!("  {}  panic: {}", when(p.at), p.message);
    }
    println!("{}: {}{}", crate::tf!("снимков настроек", "config snapshots", "instantâneos da configuração"), snaps.len(), if last_good { " + last-good" } else { "" });
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exits_and_panics_are_read_newest_first_and_junk_is_skipped() {
        let e = parse_exits("1000 0\n1100 1\nnot a line\n1200 139\n\n", 10);
        assert_eq!(e, vec![Exit { at: 1200, code: 139 }, Exit { at: 1100, code: 1 }, Exit { at: 1000, code: 0 }]);
        assert_eq!(parse_exits("1 0\n2 0\n3 0", 2).len(), 2, "the limit keeps the newest");
        let p = parse_panics("500\tthread main panicked at x.rs:1\nbad\n600\tsecond", 10);
        assert_eq!(p.iter().map(|x| x.at).collect::<Vec<_>>(), [600, 500]);
        assert!(parse_panics("", 5).is_empty());
        assert_eq!(parse_panics(&format!("1\t{}", "x".repeat(1000)), 1)[0].message.len(), 300, "a long message is cut");
    }

    #[test]
    fn the_json_has_the_fields_the_monitor_reads() {
        let j = to_json(5000, true, Some(76), &[Exit { at: 4000, code: 0 }, Exit { at: 3000, code: 139 }], &[Panic { at: 3000, message: "boom".into() }], &[(4500, "auto".into()), (4000, "theme".into())], true, &["/x/shell.json".into()], "active");
        assert_eq!((j["schema"].as_u64(), j["safe_mode"].as_bool(), j["startup_ms"].as_u64()), (Some(1), Some(true), Some(76)));
        assert_eq!(j["exits"][0]["clean"], true);
        assert_eq!(j["exits"][1]["clean"], false);
        assert_eq!(j["snapshots"][0]["n"], 1, "snapshots are numbered the way `neri config restore N` takes them");
        assert_eq!((j["last_good"].as_bool(), j["session_units"].as_str(), j["broken_files"][0].as_str()), (Some(true), Some("active"), Some("/x/shell.json")));
        // nothing known: nulls and empty lists, not missing fields
        let e = to_json(1, false, None, &[], &[], &[], false, &[], "not installed");
        assert!(e["startup_ms"].is_null() && e["exits"].as_array().unwrap().is_empty() && e["snapshots"].as_array().unwrap().is_empty());
    }
}
