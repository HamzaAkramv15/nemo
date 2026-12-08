//! nemo-updates: what is waiting, for the page, the bar and the terminal (plan UPD, step 1: read only).
//!   nemo-updates check [--no-refresh]   ask PackageKit (refreshing its lists first), write the state file, print the sentence
//!   nemo-updates check --json           the same, the state as JSON
//!   nemo-updates status [--json]        the last state, without asking anyone
use nemo_updates::model::{action, sentence, summarize, Item, Summary};
use std::path::PathBuf;

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct State {
    /// seconds since 1970 of the last successful check
    checked: u64,
    items: Vec<Item>,
    summary: Summary,
    sentence: String,
    action: Option<nemo_updates::model::Action>,
    /// the last check failed: why, in words
    error: Option<String>,
}

fn state_path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    base.join("nemo/updates.json")
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn save(s: &State) {
    let p = state_path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("json.new");
    if std::fs::write(&tmp, serde_json::to_string_pretty(s).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(tmp, p);
    }
}

fn print(s: &State, json: bool) {
    if json {
        println!("{}", serde_json::to_string(s).unwrap_or_default());
        return;
    }
    match &s.error {
        Some(e) => println!("could not check: {e}"),
        None => {
            println!("{}", s.sentence);
            for (g, names, more) in &s.summary.names {
                println!("  {:?}: {}{}", g, names.join(", "), if *more > 0 { format!(" +{more}") } else { String::new() });
            }
            if s.summary.security > 0 {
                println!("  security fixes: {}", s.summary.security);
            }
            if s.summary.restart {
                println!("  needs a restart");
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    match args.first().map(String::as_str) {
        Some("check") => {
            let mut st: State = std::fs::read_to_string(state_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let refreshed = if args.iter().any(|a| a == "--no-refresh") { Ok(()) } else { nemo_updates::pk::refresh() };
            match refreshed.and_then(|_| nemo_updates::pk::updates()) {
                Ok(mut items) => {
                    // apps and firmware: their own tools; a missing tool simply adds nothing
                    items.extend(nemo_updates::local::flatpak());
                    items.extend(nemo_updates::local::firmware());
                    let summary = summarize(&items);
                    st = State { checked: now(), sentence: sentence(&summary), action: Some(action(&summary)), items, summary, error: None };
                }
                // the last good list stays; the page says the check failed and why
                Err(e) => st.error = Some(e.to_string()),
            }
            save(&st);
            print(&st, json);
            std::process::exit(if st.error.is_some() { 1 } else { 0 });
        }
        Some("status") => {
            let st: State = std::fs::read_to_string(state_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            print(&st, json);
        }
        _ => {
            eprintln!("usage: nemo-updates check [--no-refresh] [--json] | status [--json]");
            std::process::exit(2);
        }
    }
}
