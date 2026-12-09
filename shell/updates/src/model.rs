//! The update model: items in four groups, and the sentence and button the page shows. Pure: no D-Bus, no disk.

use serde::{Deserialize, Serialize};

/// where an update belongs on the page
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    /// the desktop itself (its signed releases)
    Desktop,
    /// Flatpak apps
    Apps,
    /// the distribution's packages
    System,
    /// device firmware (fwupd)
    Firmware,
}

/// how important the distribution says an update is (PackageKit's info)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Low,
    Enhancement,
    Normal,
    Bugfix,
    Important,
    Security,
}

impl Kind {
    /// PackageKit's PkInfoEnum (pk-enum.h): 3 low, 4 enhancement, 5 normal, 6 bugfix, 7 important, 8 security; others (2 available…) count as normal
    pub fn from_pk(info: u32) -> Kind {
        match info {
            3 => Kind::Low,
            4 => Kind::Enhancement,
            6 => Kind::Bugfix,
            7 => Kind::Important,
            8 => Kind::Security,
            _ => Kind::Normal,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub group: Group,
    pub name: String,
    pub version: String,
    pub kind: Kind,
    /// where it comes from (a repository, a Flatpak remote, a device)
    pub from: String,
    /// PackageKit's full package id (System items): what `prepare` downloads
    #[serde(default)]
    pub id: String,
}

/// PackageKit's package id: «name;version;arch;data» (data: the repository, or «installed:…»)
pub fn parse_pk_id(id: &str) -> Option<(String, String, String, String)> {
    let mut p = id.splitn(4, ';');
    let (n, v, a, d) = (p.next()?, p.next()?, p.next()?, p.next().unwrap_or(""));
    (!n.is_empty() && !v.is_empty()).then(|| (n.to_string(), v.to_string(), a.to_string(), d.to_string()))
}

/// packages whose new version only takes effect with a restart of the machine (or of the session)
pub fn needs_restart(name: &str) -> bool {
    const RESTART: &[&str] = &["kernel", "kernel-core", "kernel-modules", "glibc", "systemd", "linux-firmware", "dbus", "dbus-broker", "mesa-dri-drivers", "niri", "pipewire", "wireplumber", "xdg-desktop-portal"];
    RESTART.contains(&name) || name.starts_with("kernel-") || name.starts_with("kmod-") || name.starts_with("akmod-") || name.starts_with("nvidia-") || name.starts_with("xorg-x11-drv-nvidia")
}

/// the whole picture the page draws
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub total: usize,
    pub security: usize,
    pub restart: bool,
    pub by_group: Vec<(Group, usize)>,
    /// a few names per group, the ones people know first ("Firefox, Discord +3")
    pub names: Vec<(Group, Vec<String>, usize)>,
}

/// names people recognise come first in the short list; libraries and -devel packages last
fn known_first(n: &str) -> (u8, String) {
    let lib = n.starts_with("lib") || n.ends_with("-libs") || n.ends_with("-devel") || n.ends_with("-common") || n.ends_with("-data") || n.contains("-langpack");
    (lib as u8, n.to_string())
}

pub fn summarize(items: &[Item]) -> Summary {
    let mut s = Summary { total: items.len(), security: items.iter().filter(|i| i.kind == Kind::Security).count(), restart: items.iter().any(|i| i.group == Group::Firmware || (i.group == Group::System && needs_restart(&i.name))), ..Default::default() };
    for g in [Group::Desktop, Group::Apps, Group::System, Group::Firmware] {
        let mut names: Vec<&str> = items.iter().filter(|i| i.group == g).map(|i| i.name.as_str()).collect();
        if names.is_empty() {
            continue;
        }
        // the kernel first when it is there: it is what people need to know about
        names.sort_by_key(|n| (if n.starts_with("kernel") { 0 } else { 1 }, known_first(n)));
        names.dedup();
        s.by_group.push((g, names.len()));
        let shown: Vec<String> = names.iter().take(3).map(|n| n.to_string()).collect();
        s.names.push((g, shown, names.len().saturating_sub(3)));
    }
    s
}

/// the page's main button for this summary
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// nothing waiting
    CheckAgain,
    /// only things that apply without a restart (apps, the desktop)
    UpdateNow,
    /// something needs the restart path (system packages install while the computer restarts)
    UpdateAndRestart,
}

pub fn action(s: &Summary) -> Action {
    if s.total == 0 {
        Action::CheckAgain
    } else if s.by_group.iter().any(|(g, _)| *g == Group::System || *g == Group::Firmware) {
        // system packages always go through the restart: nothing is replaced under a running session (UPD decision)
        Action::UpdateAndRestart
    } else {
        Action::UpdateNow
    }
}

/// what `neri-updates` writes and prints; the shell, the bar and the CLI read the same
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdState {
    /// seconds since 1970 of the last successful check
    pub checked: u64,
    pub items: Vec<Item>,
    pub summary: Summary,
    pub sentence: String,
    pub action: Option<Action>,
    /// the last check failed: why, in words (the last good list stays)
    pub error: Option<String>,
    /// system updates are downloaded and ready to install at the next restart (PackageKit's UpdatePrepared)
    #[serde(default)]
    pub prepared: bool,
    /// the next restart will install them (UpdateTriggered)
    #[serde(default)]
    pub scheduled: bool,
    /// the snapper snapshot taken right before the system update was scheduled (the way back)
    #[serde(default)]
    pub snapshot: Option<u32>,
    /// what the last restart-time update did: worked, how many packages, the error text (PackageKit's offline results)
    #[serde(default)]
    pub last: Option<(bool, usize, String)>,
}

/// the one sentence at the top (English; the shell translates it as usual)
pub fn sentence(s: &Summary) -> String {
    match s.total {
        0 => "Everything is up to date".into(),
        1 => "1 update is ready".into(),
        n => format!("{n} updates are ready"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sys(n: &str, k: Kind) -> Item {
        Item { group: Group::System, name: n.into(), version: "1".into(), kind: k, from: "updates".into(), id: String::new() }
    }

    #[test]
    fn a_packagekit_id_is_read() {
        assert_eq!(parse_pk_id("passt;0^20261204.ga39d958-1.fc45;x86_64;updates"), Some(("passt".into(), "0^20261204.ga39d958-1.fc45".into(), "x86_64".into(), "updates".into())));
        assert_eq!(parse_pk_id("bad"), None);
        assert_eq!(Kind::from_pk(8), Kind::Security);
        assert_eq!(Kind::from_pk(6), Kind::Bugfix);
        assert_eq!(Kind::from_pk(2), Kind::Normal, "«available» counts as a normal update");
    }

    #[test]
    fn nothing_waiting_says_so_and_offers_a_check() {
        let s = summarize(&[]);
        assert_eq!(sentence(&s), "Everything is up to date");
        assert_eq!(action(&s), Action::CheckAgain);
        assert!(!s.restart);
    }

    #[test]
    fn system_packages_go_through_the_restart_and_the_kernel_is_named_first() {
        let items = vec![sys("libtsm", Kind::Normal), sys("firefox", Kind::Security), sys("kernel-core", Kind::Normal), sys("mesa-libGL", Kind::Bugfix), sys("passt", Kind::Bugfix)];
        let s = summarize(&items);
        assert_eq!(s.total, 5);
        assert_eq!(s.security, 1);
        assert!(s.restart, "a new kernel needs a restart");
        assert_eq!(action(&s), Action::UpdateAndRestart);
        let (_, names, more) = &s.names[0];
        assert_eq!(names[0], "kernel-core");
        assert_eq!(names.len(), 3);
        assert_eq!(*more, 2);
        assert!(!names.contains(&"libtsm".to_string()), "libraries come last in the short list");
    }

    #[test]
    fn apps_alone_update_now() {
        let a = Item { group: Group::Apps, name: "org.mozilla.firefox".into(), version: "150".into(), kind: Kind::Normal, from: "flathub".into(), id: String::new() };
        let s = summarize(&[a]);
        assert_eq!(action(&s), Action::UpdateNow);
        assert_eq!(sentence(&s), "1 update is ready");
    }
}
