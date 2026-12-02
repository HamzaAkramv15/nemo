// Installers (GX5): a Windows installer is a program from the internet that runs with your rights. So it runs in a sandbox of its own: it sees the
// system read-only, a prefix it may write, and nothing of your home folder, your documents or your keys; the network is off unless you ask. Before it
// runs, the files that come with checksums are checked, so a broken or changed download is found before it is run, not after.
// A sandbox limits the harm a bad installer can do; it does not make a bad one good. Nemo does not take repacks apart, run cracks or patch
// executables.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Integrity {
    /// no checksum list next to the installer: nothing could be checked (the fingerprint is still shown)
    NoList,
    /// every listed file matches (how many)
    Ok(usize),
    Mismatch(Vec<String>),
    Missing(Vec<String>),
}

/// the checksum lists a folder may carry, with the tool that reads each
fn lists(dir: &Path) -> Vec<(PathBuf, &'static str)> {
    let mut v = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            let tool = if n == "sha256sums" || n == "sha256sums.txt" || n == "sha256sum.txt" || n.ends_with(".sha256") {
                "sha256sum"
            } else if n == "md5sums" || n == "md5sums.txt" || n == "md5sum.txt" || n.ends_with(".md5") {
                "md5sum"
            } else {
                continue;
            };
            v.push((e.path(), tool));
        }
    }
    v.sort();
    v
}

/// check the files the lists in `dir` name (`sha256sum -c` / `md5sum -c` run in the folder)
pub fn verify_dir(dir: &Path) -> Integrity {
    let all = lists(dir);
    if all.is_empty() {
        return Integrity::NoList;
    }
    let (mut bad, mut missing, mut ok) = (vec![], vec![], 0usize);
    for (list, tool) in all {
        let total = std::fs::read_to_string(&list).map(|t| t.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).count()).unwrap_or(0);
        let out = Command::new(tool).args(["-c"]).arg(&list).current_dir(dir).stdin(Stdio::null()).stderr(Stdio::null()).output();
        let Ok(out) = out else { continue };
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let mut failed = 0;
        for l in text.lines() {
            if let Some(n) = l.strip_suffix(": FAILED open or read") {
                missing.push(n.to_string());
                failed += 1;
            } else if let Some(n) = l.strip_suffix(": FAILED") {
                bad.push(n.to_string());
                failed += 1;
            }
        }
        ok += total.saturating_sub(failed);
    }
    if !bad.is_empty() {
        Integrity::Mismatch(bad)
    } else if !missing.is_empty() {
        Integrity::Missing(missing)
    } else {
        Integrity::Ok(ok)
    }
}

/// the SHA-256 of a file, for the person to compare with the publisher's (None when it cannot be read)
pub fn fingerprint(file: &Path) -> Option<String> {
    let o = Command::new("sha256sum").arg(file).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap_or("").to_string()).filter(|h| h.len() == 64)
}

/// what the sandbox gets
pub struct Sandbox<'a> {
    pub home: &'a Path,
    /// the Windows prefix the installer may write
    pub prefix: &'a Path,
    /// the folder the installer came from (read-only: it may carry data files)
    pub source: &'a Path,
    /// a folder under home that must stay readable and writable for umu (its runtime)
    pub umu: PathBuf,
    /// the runner folders (read-only)
    pub runners: PathBuf,
    pub net: bool,
    /// the Wayland socket to show the installer's window on, if any
    pub wayland: Option<PathBuf>,
    pub runtime_dir: Option<PathBuf>,
    pub x11: bool,
}

/// the `bwrap` command line up to (and including) the `--`: the installer's own command goes after it
pub fn bwrap_argv(s: &Sandbox) -> Vec<String> {
    let p = |x: &Path| x.to_string_lossy().to_string();
    let mut v: Vec<String> = ["bwrap", "--die-with-parent", "--unshare-pid", "--unshare-ipc", "--unshare-uts", "--ro-bind", "/", "/", "--dev-bind", "/dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp"].iter().map(|x| x.to_string()).collect();
    if !s.net {
        v.push("--unshare-net".into());
    }
    // the home folder is empty; only what the installer needs is put back into it
    v.extend(["--tmpfs".into(), p(s.home)]);
    for (flag, path) in [("--bind", s.prefix.to_path_buf()), ("--bind", s.umu.clone()), ("--ro-bind", s.runners.clone()), ("--ro-bind", s.source.to_path_buf())] {
        if path.exists() {
            v.extend([flag.to_string(), p(&path), p(&path)]);
        }
    }
    if s.x11 && Path::new("/tmp/.X11-unix").exists() {
        v.extend(["--ro-bind".into(), "/tmp/.X11-unix".into(), "/tmp/.X11-unix".into()]);
    }
    // the window: only the Wayland socket of the runtime folder, not the bus, not the sound server, not the keyring
    if let (Some(rt), Some(w)) = (&s.runtime_dir, &s.wayland) {
        if w.exists() {
            v.extend(["--tmpfs".into(), p(rt), "--ro-bind".into(), p(w), p(w)]);
        }
    }
    // no session bus inside: the runtime umu starts (pressure-vessel) would try to share its socket, which is not here, and stop
    v.extend(["--unsetenv".into(), "DBUS_SESSION_BUS_ADDRESS".into()]);
    v.push("--".into());
    v
}

/// programs an installer left in a prefix, the biggest first: what to put on the list. Uninstallers, redistributables and helpers are left out.
pub fn find_programs(prefix: &Path) -> Vec<PathBuf> {
    let skip = ["unins", "uninst", "setup", "vcredist", "vc_redist", "dxsetup", "dotnet", "crash", "helper", "updater", "installer", "redist", "dxwebsetup", "directx"];
    let mut out: Vec<(u64, PathBuf)> = vec![];
    let mut stack: Vec<(PathBuf, u32)> = ["Program Files", "Program Files (x86)", "Games", "GOG Games"].iter().map(|d| (prefix.join("drive_c").join(d), 0)).collect();
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let path = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() && depth < 4 {
                stack.push((path, depth + 1));
            } else if ft.is_file() {
                let n = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                if n.ends_with(".exe") && !skip.iter().any(|s| n.contains(s)) {
                    out.push((e.metadata().map(|m| m.len()).unwrap_or(0), path));
                }
            }
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    out.into_iter().map(|(_, p)| p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(t: &str) -> PathBuf {
        nemo_px::paths::private_tmp(t).unwrap()
    }
    fn sha(dir: &Path, name: &str) -> String {
        fingerprint(&dir.join(name)).unwrap()
    }

    #[test]
    fn a_folder_with_a_good_list_passes_a_changed_file_fails_a_missing_one_is_named() {
        let d = tmp("nemo-integrity");
        assert_eq!(verify_dir(&d), Integrity::NoList, "no list: nothing to check");
        std::fs::write(d.join("a.bin"), "alpha").unwrap();
        std::fs::write(d.join("b.bin"), "beta").unwrap();
        let list = format!("{}  a.bin\n{}  b.bin\n", sha(&d, "a.bin"), sha(&d, "b.bin"));
        std::fs::write(d.join("SHA256SUMS"), &list).unwrap();
        assert_eq!(verify_dir(&d), Integrity::Ok(2));
        std::fs::write(d.join("b.bin"), "beta changed").unwrap();
        assert_eq!(verify_dir(&d), Integrity::Mismatch(vec!["b.bin".into()]));
        std::fs::write(d.join("b.bin"), "beta").unwrap();
        std::fs::remove_file(d.join("a.bin")).unwrap();
        assert_eq!(verify_dir(&d), Integrity::Missing(vec!["a.bin".into()]));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn md5_lists_and_a_single_file_sha256_are_read_too() {
        let d = tmp("nemo-integrity2");
        std::fs::write(d.join("setup.exe"), "installer").unwrap();
        let h = sha(&d, "setup.exe");
        std::fs::write(d.join("setup.exe.sha256"), format!("{h}  setup.exe\n")).unwrap();
        assert_eq!(verify_dir(&d), Integrity::Ok(1));
        std::fs::remove_file(d.join("setup.exe.sha256")).unwrap();
        let md5 = String::from_utf8(Command::new("md5sum").arg(d.join("setup.exe")).output().unwrap().stdout).unwrap();
        std::fs::write(d.join("MD5SUMS"), format!("{}  setup.exe\n", md5.split_whitespace().next().unwrap())).unwrap();
        assert_eq!(verify_dir(&d), Integrity::Ok(1));
        assert_eq!(fingerprint(&d.join("nothing")), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_sandbox_hides_the_home_folder_and_gives_back_only_what_the_installer_needs() {
        let home = tmp("nemo-sb-home");
        let (prefix, src) = (home.join("prefix"), home.join("src"));
        std::fs::create_dir_all(&prefix).unwrap();
        std::fs::create_dir_all(&src).unwrap();
        let s = Sandbox { home: &home, prefix: &prefix, source: &src, umu: home.join("umu-not-there"), runners: home.join("runners-not-there"), net: false, wayland: None, runtime_dir: None, x11: false };
        let a = bwrap_argv(&s);
        let j = a.join(" ");
        assert!(j.contains("--unshare-net"), "the network is off by default");
        assert!(j.contains(&format!("--tmpfs {}", home.display())), "an empty home");
        assert!(j.contains(&format!("--bind {} {}", prefix.display(), prefix.display())), "the prefix is writable");
        assert!(j.contains(&format!("--ro-bind {} {}", src.display(), src.display())), "the installer's folder is read-only");
        assert!(!j.contains("umu-not-there"), "a folder that does not exist is not bound");
        assert!(j.contains("--unsetenv DBUS_SESSION_BUS_ADDRESS"), "the bus is not shared with an installer");
        assert_eq!(a.last().unwrap(), "--");
        let online = Sandbox { net: true, ..s };
        assert!(!bwrap_argv(&online).join(" ").contains("--unshare-net"));
    }

    #[test]
    fn what_a_sandboxed_program_can_see_is_proven_with_bwrap_itself() {
        if Command::new("bwrap").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_err() {
            eprintln!("no bwrap: the live sandbox test is skipped");
            return;
        }
        let home = tmp("nemo-sb-live");
        let (prefix, src) = (home.join("prefix"), home.join("src"));
        std::fs::create_dir_all(&prefix).unwrap();
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(home.join("secret.txt"), "private").unwrap();
        std::fs::write(src.join("data.txt"), "from the installer folder").unwrap();
        let s = Sandbox { home: &home, prefix: &prefix, source: &src, umu: home.join("none"), runners: home.join("none2"), net: false, wayland: None, runtime_dir: None, x11: false };
        let script = format!("cat '{h}/secret.txt' 2>/dev/null && echo SECRET-SEEN; cat '{s}/data.txt'; echo hi > '{p}/made.txt'; echo x > '{h}/leak.txt' 2>/dev/null; ls '{h}' | tr '\\n' ' '", h = home.display(), s = src.display(), p = prefix.display());
        let mut argv = bwrap_argv(&s);
        argv.extend(["sh".into(), "-c".into(), script]);
        let out = Command::new(&argv[0]).args(&argv[1..]).output();
        let Ok(out) = out else { return };
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        if !out.status.success() && text.is_empty() {
            eprintln!("bwrap cannot make a sandbox here ({}): the live test is skipped", String::from_utf8_lossy(&out.stderr).trim());
            return;
        }
        assert!(!text.contains("SECRET-SEEN"), "the home folder's files are hidden: {text}");
        assert!(text.contains("from the installer folder"), "the installer's own folder is readable: {text}");
        assert!(prefix.join("made.txt").exists(), "the prefix is writable");
        assert!(!home.join("leak.txt").exists(), "nothing written into the home folder reaches the real one");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_programs_an_installer_left_are_found_biggest_first_without_the_helpers() {
        let p = tmp("nemo-prefix");
        let pf = p.join("drive_c/Program Files/Some Game");
        std::fs::create_dir_all(pf.join("bin")).unwrap();
        std::fs::write(pf.join("game.exe"), vec![0u8; 5000]).unwrap();
        std::fs::write(pf.join("bin/editor.exe"), vec![0u8; 100]).unwrap();
        std::fs::write(pf.join("unins000.exe"), vec![0u8; 9000]).unwrap();
        std::fs::write(pf.join("UnityCrashHandler64.exe"), vec![0u8; 9000]).unwrap();
        std::fs::write(pf.join("vcredist_x64.exe"), vec![0u8; 9000]).unwrap();
        std::fs::write(pf.join("readme.txt"), "x").unwrap();
        let names: Vec<String> = find_programs(&p).iter().map(|x| x.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(names, ["game.exe", "editor.exe"]);
        assert!(find_programs(&p.join("nothing")).is_empty());
        let _ = std::fs::remove_dir_all(&p);
    }
}
