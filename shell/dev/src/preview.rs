// `neri-dev preview <target>`: look at one surface or component without opening anything: it renders the shot target, puts it on a
// checkerboard (so transparency shows), and prints where the picture is. `--watch` rebuilds and re-renders when a source file changes,
// so a change to the code is a picture a second later. Themes and right-to-left are switches: --theme light, --lang ar.
//
//   neri-dev preview settings:games [--theme dark|light] [--lang CODE] [--watch] [--open] [-o FILE]
//   neri-dev preview list            the targets (the same as `neri-shell shot list`)

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

/// is the square at (x, y) of the checkerboard the light one?
pub fn checker_light(x: u32, y: u32, size: u32) -> bool {
    (x / size + y / size).is_multiple_of(2)
}

/// `c` (straight alpha) over a background colour, per channel
pub fn over(c: [u8; 4], bg: [u8; 3]) -> [u8; 3] {
    let a = c[3] as u32;
    let mix = |f: u8, b: u8| ((f as u32 * a + b as u32 * (255 - a) + 127) / 255) as u8;
    [mix(c[0], bg[0]), mix(c[1], bg[1]), mix(c[2], bg[2])]
}

fn root() -> Option<PathBuf> {
    let mut d = std::env::current_dir().ok()?;
    loop {
        if d.join("shell/Cargo.toml").exists() && d.join("tools/check.sh").exists() {
            return Some(d);
        }
        if !d.pop() {
            return None;
        }
    }
}

fn newest_source(root: &Path) -> SystemTime {
    let mut newest = SystemTime::UNIX_EPOCH;
    for dir in ["shell/src", "shell/px/src"] {
        if let Ok(rd) = std::fs::read_dir(root.join(dir)) {
            for e in rd.flatten() {
                if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
                    newest = newest.max(t);
                }
            }
        }
    }
    newest
}

fn render(root: &Path, target: &str, theme: &str, lang: &str, out: &Path) -> Result<PathBuf, String> {
    let bin = root.join("shell/target/release/neri-shell");
    if !bin.exists() {
        return Err("build the release shell first: cargo build --release --manifest-path shell/Cargo.toml".into());
    }
    let dir = std::env::temp_dir().join(format!("neri-preview-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(&bin);
    cmd.args(["shot", target, "--defaults", "--transparent", "--theme", theme, "-o"]).arg(&dir);
    if !lang.is_empty() {
        cmd.args(["--lang", lang]);
    }
    // the clock stands still so a picture does not change by itself between two renders
    cmd.env("NERI_FROZEN_NOW", "1795000000");
    let o = cmd.output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    let png = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.extension().and_then(|x| x.to_str()) == Some("png")).ok_or("the shot made no picture (is the target name right? `neri-dev preview list`)")?;
    let img = image::open(&png).map_err(|e| e.to_string())?.to_rgba8();
    let mut flat = image::RgbImage::new(img.width(), img.height());
    for (x, y, p) in img.enumerate_pixels() {
        let bg = if checker_light(x, y, 8) { [74, 74, 80] } else { [58, 58, 64] };
        flat.put_pixel(x, y, image::Rgb(over(p.0, bg)));
    }
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    flat.save(out).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(out.to_path_buf())
}

pub fn run(args: &[String]) -> i32 {
    let Some(root) = root() else {
        eprintln!("preview: run it inside the neri repository");
        return 2;
    };
    if args.first().map(|s| s.as_str()) == Some("list") {
        let st = Command::new(root.join("shell/target/release/neri-shell")).args(["shot", "list"]).status();
        return if st.map(|s| s.success()).unwrap_or(false) { 0 } else { 1 };
    }
    let (mut target, mut theme, mut lang, mut watch, mut open, mut out) = (String::new(), "dark".to_string(), String::new(), false, false, None::<PathBuf>);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--theme" => theme = it.next().cloned().unwrap_or(theme),
            "--lang" => lang = it.next().cloned().unwrap_or_default(),
            "--watch" => watch = true,
            "--open" => open = true,
            "-o" => out = it.next().map(PathBuf::from),
            t if !t.starts_with('-') && target.is_empty() => target = t.to_string(),
            _ => {}
        }
    }
    if target.is_empty() {
        eprintln!("usage: neri-dev preview <target> [--theme dark|light] [--lang CODE] [--watch] [--open] [-o FILE] | list");
        return 2;
    }
    let out = out.unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/neri/preview").join(format!("{}.png", target.replace(':', "-"))));
    let mut opened = false;
    loop {
        let t0 = std::time::Instant::now();
        match render(&root, &target, &theme, &lang, &out) {
            Ok(p) => {
                println!("{}  ({} ms)", p.display(), t0.elapsed().as_millis());
                if open && !opened {
                    opened = true;
                    let _ = Command::new("xdg-open").arg(&p).spawn();
                }
            }
            Err(e) => {
                eprintln!("preview: {e}");
                if !watch {
                    return 1;
                }
            }
        }
        if !watch {
            return 0;
        }
        // wait for a source newer than the binary, rebuild, render again
        let bin = root.join("shell/target/release/neri-shell");
        loop {
            std::thread::sleep(Duration::from_millis(800));
            let built = bin.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            if newest_source(&root) > built {
                eprintln!("preview: rebuilding…");
                let ok = Command::new("cargo").args(["build", "--release", "--locked", "-q", "--manifest-path"]).arg(root.join("shell/Cargo.toml")).args(["-p", "neri-shell"]).status().map(|s| s.success()).unwrap_or(false);
                if !ok {
                    eprintln!("preview: the build failed; fix it and save again");
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checkerboard_alternates() {
        assert!(checker_light(0, 0, 8));
        assert!(!checker_light(8, 0, 8));
        assert!(!checker_light(0, 8, 8));
        assert!(checker_light(8, 8, 8));
        assert!(checker_light(7, 7, 8));
    }

    #[test]
    fn transparency_shows_the_background_and_opacity_hides_it() {
        assert_eq!(over([10, 20, 30, 255], [200, 200, 200]), [10, 20, 30]);
        assert_eq!(over([10, 20, 30, 0], [200, 100, 50]), [200, 100, 50]);
        let half = over([0, 0, 0, 128], [200, 200, 200]);
        assert!(half[0] > 90 && half[0] < 110, "{half:?}");
    }
}
