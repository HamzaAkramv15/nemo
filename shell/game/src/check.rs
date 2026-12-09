// "Why will this game not start?": the steps a start goes through, each checked on its own, and the first one that fails named. This is what
// `neri-game check ID` and `neri doctor games` show; the same checks run before a start so that the notification can say the step.

use crate::registry::{Game, Kind};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub name: &'static str,
    pub ok: bool,
    /// what was found, or what to do
    pub detail: String,
}

/// what the machine has: parameters, so that the check is tested on fake machines
pub struct Machine<'a> {
    pub home: &'a Path,
    pub on_path: &'a dyn Fn(&str) -> bool,
    pub rt: &'a neri_gpu::Report,
    /// is there a display for programs that want X (DISPLAY set)
    pub x_display: bool,
    /// the 32-bit Vulkan loader is installed
    pub lib32_vulkan: bool,
    /// how the game's last start ended, if it was ever started
    pub last: Option<&'a crate::launch::Last>,
}

fn step(name: &'static str, ok: bool, detail: impl Into<String>) -> Step {
    Step { name, ok, detail: detail.into() }
}

pub fn check(g: &Game, m: &Machine) -> Vec<Step> {
    let mut v = vec![];
    match g.kind {
        Kind::Steam => {
            v.push(step("steam", (m.on_path)("steam"), "Steam must be installed (sudo dnf install steam)"));
            v.push(step("game", g.appid.is_some(), "a Steam game has a number: neri-game scan"));
        }
        Kind::Native | Kind::Windows => {
            let exe = g.exe.as_deref();
            v.push(step("program", exe.is_some_and(|e| e.is_file()), match exe {
                Some(e) => format!("{} must exist", e.display()),
                None => "no program set for this game".to_string(),
            }));
            if g.kind == Kind::Native {
                use std::os::unix::fs::PermissionsExt;
                let exec = exe.and_then(|e| std::fs::metadata(e).ok()).is_some_and(|md| md.permissions().mode() & 0o111 != 0);
                v.push(step("runnable", exec, "the program has no execute permission: chmod +x"));
            } else {
                v.push(step("umu-launcher", (m.on_path)("umu-run"), "sudo dnf install umu-launcher"));
                let runner = crate::launch::find_runner(m.home, &g.runner);
                v.push(step("runner", runner.is_some(), if g.runner.is_empty() { "no Proton runner: neri-game prepare".to_string() } else { format!("runner {} is not there: neri-game prepare, or change the setting", g.runner) }));
                v.push(step("32-bit Vulkan", m.lib32_vulkan, "many Windows games need it: sudo dnf install vulkan-loader.i686 mesa-vulkan-drivers.i686"));
            }
            v.push(step("display", m.x_display, "no X display: xwayland-satellite must be running (it starts with niri)"));
        }
    }
    // the card the game was told to use
    let choice = neri_gpu::Choice::parse(&g.gpu);
    if choice == neri_gpu::Choice::Discrete {
        let verdict = neri_gpu::verdict(m.rt, None);
        let env = neri_gpu::launch_env(m.rt, &verdict, choice, None);
        let ok = !matches!(env.why, neri_gpu::Why::DiscreteUnavailable(_));
        v.push(step("dedicated card", ok, "it was asked for and is not available (off in the BIOS or no driver): the game runs on the other card; neri doctor games says why"));
    }
    // how the last start ended (not what an old log says: a failure that a retry cured is gone)
    if let Some(l) = m.last {
        let ok = l.code == Some(0);
        let detail = l.findings.first().map(|id| crate::rules::text(id, "en").to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| "it ended with an error and the log shows no cause: neri-game diagnose".into());
        v.push(step("last start", ok, detail));
    }
    v
}

/// the first failing step, if any
pub fn first_failure(steps: &[Step]) -> Option<&Step> {
    steps.iter().find(|s| !s.ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m<'a>(home: &'a Path, on: &'a dyn Fn(&str) -> bool, rt: &'a neri_gpu::Report, last: Option<&'a crate::launch::Last>) -> Machine<'a> {
        Machine { home, on_path: on, rt, x_display: true, lib32_vulkan: true, last }
    }
    fn tmp(t: &str) -> std::path::PathBuf {
        neri_px::paths::private_tmp(t).unwrap()
    }

    #[test]
    fn a_windows_game_on_a_bare_machine_fails_at_the_first_missing_step_in_order() {
        let h = tmp("neri-check-bare");
        let exe = h.join("g.exe");
        std::fs::write(&exe, "").unwrap();
        let mut g = Game::new("G", Kind::Windows);
        g.exe = Some(exe);
        let rt = neri_gpu::Report::default();
        let none = |_: &str| false;
        let steps = check(&g, &m(&h, &none, &rt, None));
        assert_eq!(first_failure(&steps).unwrap().name, "umu-launcher");
        let have = |_: &str| true;
        let steps = check(&g, &m(&h, &have, &rt, None));
        assert_eq!(first_failure(&steps).unwrap().name, "runner", "umu is there, the runner is not");
        let rd = h.join(".local/share/neri/runners/GE-Proton10-4");
        std::fs::create_dir_all(&rd).unwrap();
        std::fs::write(rd.join("proton"), "").unwrap();
        assert!(first_failure(&check(&g, &m(&h, &have, &rt, None))).is_none(), "everything is there");
        let mut no32 = m(&h, &have, &rt, None);
        no32.lib32_vulkan = false;
        assert_eq!(first_failure(&check(&g, &no32)).unwrap().name, "32-bit Vulkan");
        let mut nox = m(&h, &have, &rt, None);
        nox.x_display = false;
        assert_eq!(first_failure(&check(&g, &nox)).unwrap().name, "display");
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn a_missing_program_a_missing_permission_and_a_known_log_line_are_named() {
        let h = tmp("neri-check-prog");
        let rt = neri_gpu::Report::default();
        let have = |_: &str| true;
        let mut g = Game::new("N", Kind::Native);
        assert_eq!(first_failure(&check(&g, &m(&h, &have, &rt, None))).unwrap().name, "program");
        let sh = h.join("run.sh");
        std::fs::write(&sh, "#!/bin/sh\n").unwrap();
        g.exe = Some(sh.clone());
        assert_eq!(first_failure(&check(&g, &m(&h, &have, &rt, None))).unwrap().name, "runnable");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&sh, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(first_failure(&check(&g, &m(&h, &have, &rt, None))).is_none());
        let failed = crate::launch::Last { code: Some(1), findings: vec!["d3d11-device".into()], at: 1 };
        let bad = check(&g, &m(&h, &have, &rt, Some(&failed)));
        let f = first_failure(&bad).unwrap();
        assert_eq!(f.name, "last start");
        assert!(f.detail.contains("WineD3D"), "{}", f.detail);
        // a start that worked after a retry leaves nothing to complain about
        let worked = crate::launch::Last { code: Some(0), findings: vec![], at: 2 };
        assert!(first_failure(&check(&g, &m(&h, &have, &rt, Some(&worked)))).is_none(), "a game that worked is not flagged by its past");
        // a dedicated card that is not there is a step of its own
        g.gpu = "discrete".into();
        assert_eq!(first_failure(&check(&g, &m(&h, &have, &rt, None))).unwrap().name, "dedicated card");
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn steam_games_need_steam_and_a_number() {
        let h = tmp("neri-check-steam");
        let rt = neri_gpu::Report::default();
        let mut g = Game::new("P", Kind::Steam);
        let none = |_: &str| false;
        assert_eq!(first_failure(&check(&g, &m(&h, &none, &rt, None))).unwrap().name, "steam");
        let have = |_: &str| true;
        assert_eq!(first_failure(&check(&g, &m(&h, &have, &rt, None))).unwrap().name, "game");
        g.appid = Some(620);
        assert!(first_failure(&check(&g, &m(&h, &have, &rt, None))).is_none());
        let _ = std::fs::remove_dir_all(&h);
    }
}
