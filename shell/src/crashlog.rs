// A log of the shell's own panics, and the safe mode that follows repeated ones. A crash that leaves a report is the cheap case:
// Rust prints a message, the shell dies, niri restarts it. If it does that three times in ten minutes the cause is probably something
// the person added (a script, a widget), so the next start leaves their scripts out and says so, and the desktop stays usable.
// (A crash by signal leaves no line here: `nemo health` also asks coredumpctl.)
// i18n: none (log lines are for developers)

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static SAFE: AtomicBool = AtomicBool::new(false);

pub fn path() -> PathBuf {
    crate::config::state_dir().join("crashes.log")
}

/// the shell started in safe mode: the person's scripts are left out until a start that is not preceded by crashes
pub fn safe() -> bool {
    SAFE.load(Ordering::Relaxed)
}

/// how many panics lie within `window` seconds before `now` (a line is `<unix time>\t<message>`)
pub fn recent(log: &str, now: u64, window: u64) -> u32 {
    log.lines().filter_map(|l| l.split('\t').next()?.parse::<u64>().ok()).filter(|t| *t <= now && now - *t <= window).count() as u32
}

pub const LIMIT: u32 = 3;
pub const WINDOW: u64 = 600;

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// at the start of the shell: look at the log, decide on safe mode, and keep writing panics to it from now on
pub fn start() {
    let log = std::fs::read_to_string(path()).unwrap_or_default();
    if recent(&log, now(), WINDOW) >= LIMIT {
        SAFE.store(true, Ordering::Relaxed);
        eprintln!("nemo: the shell panicked {LIMIT} times in the last {} minutes: starting in safe mode (your scripts are left out)", WINDOW / 60);
    }
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.to_string().replace(['\n', '\t'], " ");
        let mut log = std::fs::read_to_string(path()).unwrap_or_default();
        log.push_str(&format!("{}\t{}\n", now(), msg.chars().take(300).collect::<String>()));
        // keep it short: the last 100 lines
        let keep: Vec<&str> = log.lines().collect();
        let tail = keep[keep.len().saturating_sub(100)..].join("\n") + "\n";
        let _ = std::fs::create_dir_all(path().parent().unwrap_or(std::path::Path::new(".")));
        let _ = std::fs::write(path(), tail);
        prev(info);
    }));
}

/// panics recorded in the last day
pub fn last_day() -> u32 {
    recent(&std::fs::read_to_string(path()).unwrap_or_default(), now(), 86400)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_panics_in_ten_minutes_are_a_loop() {
        let log = "1000\tboom\n1100\tboom\n1200\tboom\n";
        assert_eq!(recent(log, 1300, WINDOW), 3);
        assert!(recent(log, 1300, WINDOW) >= LIMIT);
    }

    #[test]
    fn old_panics_and_garbage_do_not_count() {
        let log = "100\told\nnot a time\tx\n\n5000\trecent\n";
        assert_eq!(recent(log, 5200, WINDOW), 1);
        assert_eq!(recent("", 5200, WINDOW), 0);
        assert_eq!(recent("9999999999\tfuture\n", 5200, WINDOW), 0, "a line from the future is not a crash");
    }
}
