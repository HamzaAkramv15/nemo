// The graphics cards of a machine, and what a game needs to run on the one chosen (F6 and GX1 of the plan). First the PCI bus ("is the card
// there"), then the driver ("is it bound"), then Vulkan ("does a game see it"). Games that want the dedicated card silently run on the integrated
// one when the laptop's firmware switched it off (ASUS Eco mode: /sys/devices/platform/asus-nb-wmi/dgpu_disable = 1) or it has no driver.
// This crate only reads and decides; the words for a person are in the shell (it has the translations), and switching a mode without the
// person's knowledge never happens: Eco is battery, and the choice is theirs. Everything is read under a root, so it is tested on fake trees.

use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Gpu {
    /// intel | nvidia | amd | other
    pub vendor: &'static str,
    pub pci: String,
    /// имя драйвера, к которому привязано устройство (None — не привязано)
    pub driver: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub gpus: Vec<Gpu>,
    /// прошивка ASUS: Some(true) — дискретная карта выключена
    pub asus_dgpu_disabled: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    /// одна видеокарта (или нет дискретной): переключать нечего
    NoDiscrete,
    /// дискретная работает: есть на шине, есть драйвер (и, если проверяли, видна в Vulkan)
    Ok(&'static str),
    /// выключена прошивкой ноутбука (Eco)
    OffByFirmware,
    /// на шине есть, драйвера нет
    NoDriver(&'static str),
    /// драйвер есть, но в Vulkan её нет
    NotInVulkan(&'static str),
}

fn vendor_of(id: &str) -> &'static str {
    match id.trim().trim_start_matches("0x").to_lowercase().as_str() {
        "8086" => "intel",
        "10de" => "nvidia",
        "1002" | "1022" => "amd",
        _ => "other",
    }
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

/// видеокарты по `root`/sys (в машине root = «/»): класс PCI 0x03xxxx — дисплейные устройства
pub fn scan(root: &Path) -> Report {
    let mut gpus = vec![];
    if let Ok(rd) = std::fs::read_dir(root.join("sys/bus/pci/devices")) {
        for e in rd.flatten() {
            let d = e.path();
            if !read(&d.join("class")).trim_start_matches("0x").starts_with("03") {
                continue;
            }
            let driver = std::fs::read_link(d.join("driver")).ok().and_then(|l| l.file_name().map(|n| n.to_string_lossy().to_string()));
            gpus.push(Gpu { vendor: vendor_of(&read(&d.join("vendor"))), pci: e.file_name().to_string_lossy().to_string(), driver });
        }
    }
    gpus.sort_by(|a, b| a.pci.cmp(&b.pci));
    let asus = read(&root.join("sys/devices/platform/asus-nb-wmi/dgpu_disable"));
    Report { gpus, asus_dgpu_disabled: match asus.as_str() { "1" => Some(true), "0" => Some(false), _ => None } }
}

/// названия устройств из `vulkaninfo --summary` (строки «deviceName = …»)
pub fn vulkan_devices(summary: &str) -> Vec<String> {
    summary.lines().filter_map(|l| l.trim().strip_prefix("deviceName").and_then(|r| r.split_once('=')).map(|(_, n)| n.trim().to_string())).collect()
}

fn discrete(r: &Report) -> Vec<&Gpu> {
    r.gpus.iter().filter(|g| g.vendor == "nvidia" || (g.vendor == "amd" && r.gpus.len() > 1)).collect()
}

/// итог по шагам PCI → драйвер → Vulkan; `vulkan` — None, если Vulkan не проверяли (быстрая проверка без vulkaninfo)
pub fn verdict(r: &Report, vulkan: Option<&[String]>) -> Verdict {
    let d = discrete(r);
    if d.is_empty() {
        return if r.asus_dgpu_disabled == Some(true) { Verdict::OffByFirmware } else { Verdict::NoDiscrete };
    }
    let g = d[0];
    if g.driver.is_none() {
        return Verdict::NoDriver(g.vendor);
    }
    if let Some(v) = vulkan {
        let word = if g.vendor == "nvidia" { "nvidia" } else { "amd" };
        let radeon = g.vendor == "amd";
        if !v.is_empty() && !v.iter().any(|n| { let n = n.to_lowercase(); n.contains(word) || (radeon && n.contains("radeon")) }) {
            return Verdict::NotInVulkan(g.vendor);
        }
    }
    Verdict::Ok(g.vendor)
}

// ── which card a game runs on (GX1) ─────────────────────────────────────────────────────────────────────────────────────────────────────

/// what a person (or a game's own setting) asks for
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// the system's way: the integrated card, or the only one
    #[default]
    Auto,
    /// keep the game off the dedicated card
    Integrated,
    /// run it on the dedicated card
    Discrete,
}

impl Choice {
    pub fn parse(s: &str) -> Choice {
        match s.trim() {
            "integrated" | "igpu" | "eco" => Choice::Integrated,
            "discrete" | "dedicated" | "dgpu" | "nvidia" => Choice::Discrete,
            _ => Choice::Auto,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Choice::Auto => "auto",
            Choice::Integrated => "integrated",
            Choice::Discrete => "discrete",
        }
    }
}

/// one card as switcheroo-control (the system's service for this) describes it
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SwGpu {
    pub name: String,
    /// the card the system uses without any variable
    pub default: bool,
    /// the variables that make a program use this card
    pub env: Vec<(String, String)>,
}

/// where the variables came from, for `neri doctor games` and the game's page
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// nothing to set: the system's default is what was asked for
    Default,
    /// the system's own table (switcheroo-control) gave them
    System,
    /// Neri's table for this vendor and driver
    Table(&'static str),
    /// the dedicated card was asked for and cannot be used (the verdict says why): no variables, the game runs on what works
    DiscreteUnavailable(Verdict),
    /// the game is kept off the dedicated card for Vulkan too
    KeepOff,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaunchEnv {
    pub vars: Vec<(String, String)>,
    pub why: Why,
}

fn kv(k: &str, v: &str) -> (String, String) {
    (k.to_string(), v.to_string())
}

/// the variables for a game: pure, over a scan (`r`), its verdict and the choice. `sw`: the system's table when switcheroo-control answered.
/// Never sets `VK_DRIVER_FILES`: forcing ICD paths breaks the 32-bit lookup under Proton.
/// The NVIDIA names are those of the PRIME Render Offload chapter of NVIDIA's driver README (`__NV_PRIME_RENDER_OFFLOAD`,
/// `__GLX_VENDOR_LIBRARY_NAME`, `__VK_LAYER_NV_optimus`, the glvnd EGL vendor file); Mesa's is `DRI_PRIME`. They are exercised on fake
/// trees only until a hybrid machine runs them (the 🔑 GPU session of the plan).
pub fn launch_env(r: &Report, v: &Verdict, choice: Choice, sw: Option<&[SwGpu]>) -> LaunchEnv {
    let none = |why: Why| LaunchEnv { vars: vec![], why };
    match choice {
        Choice::Auto => none(Why::Default),
        Choice::Integrated => {
            // on a hybrid NVIDIA the Vulkan loader lists both cards and a game may take the dedicated one: hide it from them
            if matches!(v, Verdict::Ok("nvidia")) && discrete_driver(r) == Some("nvidia") {
                LaunchEnv { vars: vec![kv("__VK_LAYER_NV_optimus", "non_NVIDIA_only")], why: Why::KeepOff }
            } else {
                none(Why::Default)
            }
        }
        Choice::Discrete => {
            let Verdict::Ok(vendor) = v else { return none(Why::DiscreteUnavailable(v.clone())) };
            if let Some(g) = sw.and_then(|l| l.iter().find(|g| !g.default && !g.env.is_empty())) {
                return LaunchEnv { vars: g.env.clone(), why: Why::System };
            }
            if *vendor == "nvidia" && discrete_driver(r) == Some("nvidia") {
                LaunchEnv {
                    vars: vec![
                        kv("__NV_PRIME_RENDER_OFFLOAD", "1"),
                        kv("__GLX_VENDOR_LIBRARY_NAME", "nvidia"),
                        kv("__VK_LAYER_NV_optimus", "NVIDIA_only"),
                        kv("__EGL_VENDOR_LIBRARY_FILENAMES", "/usr/share/glvnd/egl_vendor.d/10_nvidia.json"),
                    ],
                    why: Why::Table("nvidia"),
                }
            } else {
                // AMD next to Intel, or NVIDIA on the open nouveau driver: Mesa picks the other card
                LaunchEnv { vars: vec![kv("DRI_PRIME", "1")], why: Why::Table("mesa") }
            }
        }
    }
}

fn discrete_driver(r: &Report) -> Option<&str> {
    discrete(r).first().and_then(|g| g.driver.as_deref())
}

/// switcheroo-control's answer as `busctl --json=short get-property … GPUs` prints it: a list of cards, each with its name, whether it is the
/// default and the variables that select it. None when it is not that or lists no card.
pub fn parse_switcheroo(json: &str) -> Option<Vec<SwGpu>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let mut out = vec![];
    for g in v.get("data")?.as_array()? {
        let get = |k: &str| g.get(k).and_then(|x| x.get("data"));
        let env: Vec<String> = get("Environment").and_then(|e| e.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
        out.push(SwGpu {
            name: get("Name").and_then(|n| n.as_str()).unwrap_or_default().to_string(),
            default: get("Default").and_then(|d| d.as_bool()).unwrap_or(false),
            env: env.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0].clone(), c[1].clone())).collect(),
        });
    }
    (!out.is_empty()).then_some(out)
}

/// the table of switcheroo-control over the system bus, asked through `busctl` (no D-Bus code of our own: it would add hundreds of kB to every program
/// that links this); None when the service or `busctl` is not there. Gives up after 3 s so a stuck service cannot hold a game back.
pub fn switcheroo() -> Option<Vec<SwGpu>> {
    let o = std::process::Command::new("busctl")
        .args(["--json=short", "--timeout=3", "--system", "get-property", "net.hadess.SwitcherooControl", "/net/hadess/SwitcherooControl", "net.hadess.SwitcherooControl", "GPUs"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    parse_switcheroo(&String::from_utf8_lossy(&o.stdout))
}

// ── drivers that are there but do not work (GX1, generic rule for other machines) ────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub enum DriverIssue {
    /// the NVIDIA userspace is installed and a card is on the bus, but the running kernel has no `nvidia` module (the usual result of a kernel
    /// update before the module was rebuilt)
    NvidiaNoModule,
    /// `nvidia_drm` is loaded without modesetting: Wayland compositors and games need it
    NvidiaNoModeset,
    /// an NVIDIA card is bound to the open nouveau driver while the proprietary driver is installed
    NouveauWithProprietary,
    /// the loaded module and the userspace libraries are of different versions: nothing starts until a reboot or a reinstall
    VersionMismatch { module: String, userspace: String },
}

/// version of the NVIDIA userspace libraries: the suffix of `libGLX_nvidia.so.<version>`
fn nvidia_userspace(root: &Path) -> Option<String> {
    for d in ["usr/lib64", "usr/lib/x86_64-linux-gnu", "usr/lib", "usr/lib/nvidia"] {
        if let Ok(rd) = std::fs::read_dir(root.join(d)) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if let Some(v) = n.strip_prefix("libGLX_nvidia.so.") {
                    if v.chars().next().is_some_and(|c| c.is_ascii_digit()) && v.matches('.').count() >= 1 {
                        return Some(v.to_string());
                    }
                }
            }
        }
    }
    None
}

/// is there a module `name` for the kernel `kernel` (`modules.dep` lists every module the kernel can load)
pub fn kernel_has_module(root: &Path, kernel: &str, name: &str) -> bool {
    let dep = root.join("lib/modules").join(kernel.trim()).join("modules.dep");
    std::fs::read_to_string(dep).map(|t| t.lines().any(|l| l.split(':').next().unwrap_or("").rsplit('/').next().is_some_and(|f| f.strip_prefix(name).is_some_and(|rest| rest.starts_with(".ko"))))).unwrap_or(false)
}

/// what is wrong with the graphics drivers, from the bus (`scan`) and the module tree, under `root`; empty when there is no NVIDIA card or all is well
pub fn check_drivers(root: &Path, kernel: &str) -> Vec<DriverIssue> {
    let r = scan(root);
    let nv: Vec<&Gpu> = r.gpus.iter().filter(|g| g.vendor == "nvidia").collect();
    if nv.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    let user = nvidia_userspace(root);
    let loaded = root.join("sys/module/nvidia").exists();
    if user.is_some() && !loaded && !kernel_has_module(root, kernel, "nvidia") {
        out.push(DriverIssue::NvidiaNoModule);
    }
    if nv.iter().any(|g| g.driver.as_deref() == Some("nouveau")) && user.is_some() {
        out.push(DriverIssue::NouveauWithProprietary);
    }
    if loaded {
        let modeset = std::fs::read_to_string(root.join("sys/module/nvidia_drm/parameters/modeset")).map(|s| s.trim().to_string()).ok();
        if modeset.as_deref().is_some_and(|m| m != "Y") {
            out.push(DriverIssue::NvidiaNoModeset);
        }
        let module = std::fs::read_to_string(root.join("sys/module/nvidia/version")).map(|s| s.trim().to_string()).unwrap_or_default();
        if let Some(u) = user {
            if !module.is_empty() && module != u {
                out.push(DriverIssue::VersionMismatch { module, userspace: u });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn tree(devs: &[(&str, &str, &str, Option<&str>)]) -> std::path::PathBuf {
        let d = neri_px::paths::private_tmp("neri-gpu-lib").unwrap();
        let pci = d.join("sys/bus/pci/devices");
        std::fs::create_dir_all(&pci).unwrap();
        for (addr, vendor, class, drv) in devs {
            let p = pci.join(addr);
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("vendor"), format!("{vendor}\n")).unwrap();
            std::fs::write(p.join("class"), format!("{class}\n")).unwrap();
            if let Some(n) = drv {
                let dr = d.join("sys/bus/pci/drivers").join(n);
                std::fs::create_dir_all(&dr).unwrap();
                symlink(&dr, p.join("driver")).unwrap();
            }
        }
        d
    }
    fn file(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    const INTEL: (&str, &str, &str, Option<&str>) = ("0000:00:02.0", "0x8086", "0x030000", Some("i915"));
    const NV: (&str, &str, &str, Option<&str>) = ("0000:01:00.0", "0x10de", "0x030200", Some("nvidia"));
    const NOUVEAU: (&str, &str, &str, Option<&str>) = ("0000:01:00.0", "0x10de", "0x030200", Some("nouveau"));

    fn env_of(devs: &[(&str, &str, &str, Option<&str>)], c: Choice, sw: Option<&[SwGpu]>) -> LaunchEnv {
        let d = tree(devs);
        let r = scan(&d);
        let out = launch_env(&r, &verdict(&r, None), c, sw);
        let _ = std::fs::remove_dir_all(&d);
        out
    }
    fn names(e: &LaunchEnv) -> Vec<&str> {
        e.vars.iter().map(|(k, _)| k.as_str()).collect()
    }

    #[test]
    fn the_card_that_is_off_gets_no_variables_whatever_is_asked() {
        // this laptop: the firmware switched the dedicated card off, only Intel is on the bus. NVIDIA variables without the NVIDIA driver
        // would stop OpenGL games from starting, so none are set and the verdict says why
        let e = env_of(&[INTEL], Choice::Discrete, None);
        assert!(e.vars.is_empty());
        assert_eq!(e.why, Why::DiscreteUnavailable(Verdict::NoDiscrete));
        // a card on the bus without a driver: the same
        let e = env_of(&[INTEL, ("0000:01:00.0", "0x10de", "0x030200", None)], Choice::Discrete, None);
        assert!(e.vars.is_empty());
        assert_eq!(e.why, Why::DiscreteUnavailable(Verdict::NoDriver("nvidia")));
    }

    #[test]
    fn nvidia_with_its_driver_gets_the_offload_variables_and_only_those() {
        let e = env_of(&[INTEL, NV], Choice::Discrete, None);
        assert_eq!(names(&e), ["__NV_PRIME_RENDER_OFFLOAD", "__GLX_VENDOR_LIBRARY_NAME", "__VK_LAYER_NV_optimus", "__EGL_VENDOR_LIBRARY_FILENAMES"]);
        assert!(e.vars.contains(&kv("__VK_LAYER_NV_optimus", "NVIDIA_only")));
        assert_eq!(e.why, Why::Table("nvidia"));
        assert!(!names(&e).contains(&"VK_DRIVER_FILES"), "forcing ICD paths breaks 32-bit lookups under Proton: never");
    }

    #[test]
    fn mesa_cards_and_nouveau_use_dri_prime() {
        let amd = [("0000:00:08.1", "0x1002", "0x030000", Some("amdgpu")), ("0000:03:00.0", "0x1002", "0x030000", Some("amdgpu"))];
        assert_eq!(env_of(&amd, Choice::Discrete, None).vars, vec![kv("DRI_PRIME", "1")]);
        assert_eq!(env_of(&[INTEL, NOUVEAU], Choice::Discrete, None).vars, vec![kv("DRI_PRIME", "1")], "the open driver is Mesa's: DRI_PRIME, not the NVIDIA names");
    }

    #[test]
    fn integrated_and_auto_keep_a_hybrid_nvidia_out_of_vulkan_and_leave_the_rest() {
        let e = env_of(&[INTEL, NV], Choice::Integrated, None);
        assert_eq!(e.vars, vec![kv("__VK_LAYER_NV_optimus", "non_NVIDIA_only")]);
        assert_eq!(e.why, Why::KeepOff);
        assert!(env_of(&[INTEL, NV], Choice::Auto, None).vars.is_empty(), "auto is the system's way: nothing");
        assert!(env_of(&[INTEL], Choice::Integrated, None).vars.is_empty(), "one card: nothing to keep off");
        assert!(env_of(&[INTEL, NOUVEAU], Choice::Integrated, None).vars.is_empty());
    }

    #[test]
    fn the_systems_own_table_wins_when_it_is_there() {
        let sw = [
            SwGpu { name: "Intel".into(), default: true, env: vec![kv("DRI_PRIME", "pci-0000_00_02_0")] },
            SwGpu { name: "NVIDIA".into(), default: false, env: vec![kv("__GLX_VENDOR_LIBRARY_NAME", "nvidia"), kv("__NV_PRIME_RENDER_OFFLOAD", "1")] },
        ];
        let e = env_of(&[INTEL, NV], Choice::Discrete, Some(&sw));
        assert_eq!(e.why, Why::System);
        assert_eq!(e.vars, sw[1].env);
        // the default card's variables are never used for the dedicated choice, and a table with nothing for it falls back to Neri's own
        let only_default = [sw[0].clone()];
        assert_eq!(env_of(&[INTEL, NV], Choice::Discrete, Some(&only_default)).why, Why::Table("nvidia"));
    }

    #[test]
    fn the_answer_of_switcheroo_control_is_read() {
        // the answer of this very laptop (busctl --json=short get-property …): one card
        let one = r#"{"type":"aa{sv}","data":[{"Name":{"type":"s","data":"Intel Corporation Raptor Lake-P [UHD Graphics]"},"Environment":{"type":"as","data":["DRI_PRIME","pci-0000_00_02_0","VK_LOADER_DRIVERS_SELECT","*intel*"]},"Default":{"type":"b","data":true},"Discrete":{"type":"b","data":false}}]}"#;
        let g = parse_switcheroo(one).unwrap();
        assert_eq!(g.len(), 1);
        assert!(g[0].default && g[0].name.starts_with("Intel"));
        assert_eq!(g[0].env, vec![kv("DRI_PRIME", "pci-0000_00_02_0"), kv("VK_LOADER_DRIVERS_SELECT", "*intel*")]);
        // two cards: the table is used for the dedicated choice and not for the default one
        let two = r#"{"type":"aa{sv}","data":[{"Name":{"type":"s","data":"Intel"},"Environment":{"type":"as","data":["DRI_PRIME","pci-0000_00_02_0"]},"Default":{"type":"b","data":true}},{"Name":{"type":"s","data":"NVIDIA"},"Environment":{"type":"as","data":["__GLX_VENDOR_LIBRARY_NAME","nvidia","__NV_PRIME_RENDER_OFFLOAD","1"]},"Default":{"type":"b","data":false}}]}"#;
        let sw = parse_switcheroo(two).unwrap();
        assert_eq!(env_of(&[INTEL, NV], Choice::Discrete, Some(&sw)).vars, vec![kv("__GLX_VENDOR_LIBRARY_NAME", "nvidia"), kv("__NV_PRIME_RENDER_OFFLOAD", "1")]);
        for bad in ["", "nonsense", "{}", r#"{"data":[]}"#, r#"{"data":"x"}"#] {
            assert!(parse_switcheroo(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn choices_are_read_from_words_and_written_back() {
        for (s, c) in [("", Choice::Auto), ("auto", Choice::Auto), ("nonsense", Choice::Auto), ("integrated", Choice::Integrated), ("eco", Choice::Integrated), ("discrete", Choice::Discrete), ("nvidia", Choice::Discrete)] {
            assert_eq!(Choice::parse(s), c, "{s:?}");
        }
        for c in [Choice::Auto, Choice::Integrated, Choice::Discrete] {
            assert_eq!(Choice::parse(c.as_str()), c);
        }
    }

    #[test]
    fn a_kernel_without_the_nvidia_module_is_named() {
        let d = tree(&[INTEL, NV]);
        file(&d, "usr/lib64/libGLX_nvidia.so.565.77.01", "");
        // the running kernel has a modules.dep, and no nvidia.ko in it (nvidia-drm.ko must not be taken for it)
        file(&d, "lib/modules/6.12.1/modules.dep", "kernel/drivers/gpu/drm/nvidia-drm.ko.xz:\nkernel/drivers/gpu/drm/i915/i915.ko.xz:\n");
        assert_eq!(check_drivers(&d, "6.12.1"), vec![DriverIssue::NvidiaNoModule]);
        // once the module is built for that kernel the complaint goes away
        file(&d, "lib/modules/6.12.1/modules.dep", "extra/nvidia.ko.xz:\nkernel/drivers/gpu/drm/nvidia-drm.ko.xz:\n");
        assert!(check_drivers(&d, "6.12.1").is_empty());
        // and a loaded module needs no modules.dep line at all
        file(&d, "lib/modules/6.12.1/modules.dep", "");
        std::fs::create_dir_all(d.join("sys/module/nvidia")).unwrap();
        file(&d, "sys/module/nvidia/version", "565.77.01\n");
        assert!(check_drivers(&d, "6.12.1").is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn modeset_version_and_nouveau_problems_are_named() {
        let d = tree(&[INTEL, NV]);
        file(&d, "usr/lib64/libGLX_nvidia.so.565.77.01", "");
        std::fs::create_dir_all(d.join("sys/module/nvidia")).unwrap();
        file(&d, "sys/module/nvidia/version", "565.57.01\n");
        file(&d, "sys/module/nvidia_drm/parameters/modeset", "N\n");
        let issues = check_drivers(&d, "6.12.1");
        assert!(issues.contains(&DriverIssue::NvidiaNoModeset));
        assert!(issues.contains(&DriverIssue::VersionMismatch { module: "565.57.01".into(), userspace: "565.77.01".into() }));
        file(&d, "sys/module/nvidia_drm/parameters/modeset", "Y\n");
        file(&d, "sys/module/nvidia/version", "565.77.01\n");
        assert!(check_drivers(&d, "6.12.1").is_empty());
        let nz = tree(&[INTEL, NOUVEAU]);
        file(&nz, "usr/lib64/libGLX_nvidia.so.565.77.01", "");
        // nouveau holds the card although the proprietary libraries are installed (and with no module built, that is named too)
        let issues = check_drivers(&nz, "6.12.1");
        assert!(issues.contains(&DriverIssue::NouveauWithProprietary) && issues.contains(&DriverIssue::NvidiaNoModule), "{issues:?}");
        // no NVIDIA card on the bus (this laptop with the card off): nothing to check, nothing to say
        let none = tree(&[INTEL]);
        file(&none, "usr/lib64/libGLX_nvidia.so.565.77.01", "");
        assert!(check_drivers(&none, "6.12.1").is_empty());
        for p in [d, nz, none] {
            let _ = std::fs::remove_dir_all(p);
        }
    }
}
