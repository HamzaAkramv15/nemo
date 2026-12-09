// Game saves (GX7): Ludusavi knows where thousands of games keep their saves; Neri only asks it to copy them. Nothing is installed here: with no
// Ludusavi the row in doctor says how to get it (the Flathub package or the program itself).

use std::path::Path;

/// the command that runs Ludusavi: the program on PATH, or the Flatpak
pub fn tool(on_path: &dyn Fn(&str) -> bool, flatpak_has: bool) -> Option<Vec<String>> {
    if on_path("ludusavi") {
        Some(vec!["ludusavi".into()])
    } else if flatpak_has && on_path("flatpak") {
        Some(vec!["flatpak".into(), "run".into(), "com.mtkennerly.ludusavi".into()])
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Backup,
    Restore,
    List,
}

/// the whole command for `op` on the game called `name` (Ludusavi's name for it: the game's name on the list), backups kept in `dir`
pub fn command(tool: &[String], op: Op, name: &str, dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = tool.to_vec();
    let d = dir.to_string_lossy().to_string();
    match op {
        Op::Backup => v.extend(["backup".into(), "--force".into(), "--path".into(), d, name.into()]),
        Op::Restore => v.extend(["restore".into(), "--force".into(), "--path".into(), d, name.into()]),
        Op::List => v.extend(["backups".into(), "--path".into(), d, name.into()]),
    }
    v
}

pub fn dir(home: &Path) -> std::path::PathBuf {
    home.join(".local/share/neri/saves")
}

/// the Flatpak is installed (one `flatpak info` call; false without flatpak)
pub fn flatpak_has() -> bool {
    std::process::Command::new("flatpak").args(["info", "com.mtkennerly.ludusavi"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_is_the_program_or_the_flatpak_or_nothing() {
        let both = |_: &str| true;
        assert_eq!(tool(&both, true), Some(vec!["ludusavi".to_string()]), "the program wins");
        let fp = |p: &str| p == "flatpak";
        assert_eq!(tool(&fp, true).unwrap(), ["flatpak", "run", "com.mtkennerly.ludusavi"]);
        assert!(tool(&fp, false).is_none(), "flatpak without the package");
        assert!(tool(&|_: &str| false, true).is_none());
    }

    #[test]
    fn the_commands_name_the_game_and_keep_the_backups_in_our_folder() {
        let t = vec!["ludusavi".to_string()];
        let d = dir(Path::new("/home/me"));
        assert_eq!(command(&t, Op::Backup, "Being a DIK", &d).join(" "), "ludusavi backup --force --path /home/me/.local/share/neri/saves Being a DIK".replace("Being a DIK", "Being a DIK"));
        assert_eq!(command(&t, Op::Backup, "Being a DIK", &d).last().unwrap(), "Being a DIK", "the name is one argument, not split");
        assert_eq!(command(&t, Op::Restore, "G", &d)[1], "restore");
        assert_eq!(command(&t, Op::List, "G", &d)[1], "backups");
    }
}
