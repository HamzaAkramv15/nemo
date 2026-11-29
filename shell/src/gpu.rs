// Видеокарты: правда о том, что есть в машине (F6 плана). Сначала шина PCI («есть ли карта»), потом драйвер («привязан ли»), потом
// Vulkan («видит ли её игра»). Игры, которым нужна дискретная карта, молча идут на встроенную, если она выключена прошивкой ноутбука
// (режим Eco у ASUS: /sys/devices/platform/asus-nb-wmi/dgpu_disable = 1) или у неё нет драйвера. Здесь только читаем и объясняем;
// переключать режим без ведома человека нельзя: Eco — это батарея, и выбор его. Всё читается по корню `root`, поэтому проверяется
// на поддельных деревьях sysfs.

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

/// (важность, текст) для страницы игр и `nemo doctor games`; None — говорить нечего
pub fn message(v: &Verdict, asusctl: bool, chosen: bool) -> Option<(bool, String)> {
    Some(match v {
        Verdict::NoDiscrete => return None,
        Verdict::Ok(_) => return None,
        Verdict::OffByFirmware if chosen => {
            // человек выключил карту ради батареи: это его выбор, не поломка; одной тихой строкой, как вернуть
            let how = if asusctl { "asusctl armoury set dgpu_disable 0" } else { "Hybrid" };
            (false, crate::tf!("Дискретная видеокарта выключена по твоему выбору (батарея): игры идут на встроенной. Включить: {}.", "The dedicated graphics card is off by your choice (battery): games run on the integrated GPU. To turn it on: {}.", "A placa de vídeo dedicada está desligada por sua escolha (bateria): os jogos usam a integrada. Para ligar: {}.", how))
        }
        Verdict::OffByFirmware => {
            let how = if asusctl {
                crate::tf!("Включить: asusctl armoury set dgpu_disable 0 (или режим Hybrid в BIOS) и перезагрузиться; ноутбук будет брать больше энергии.", "To turn it on: asusctl armoury set dgpu_disable 0 (or Hybrid mode in the BIOS) and restart; the laptop will use more power.", "Para ligar: asusctl armoury set dgpu_disable 0 (ou o modo Hybrid na BIOS) e reiniciar; o notebook vai gastar mais energia.")
            } else {
                crate::tf!("Включить можно режимом Hybrid в BIOS или утилитой ноутбука, потом перезагрузиться; ноутбук будет брать больше энергии.", "You can turn it on with Hybrid mode in the BIOS or the laptop's own tool, then restart; the laptop will use more power.", "Você pode ligar com o modo Hybrid na BIOS ou a ferramenta do notebook e reiniciar; o notebook vai gastar mais energia.")
            };
            (true, format!("{} {}", crate::tf!("Дискретная видеокарта выключена прошивкой ноутбука (режим Eco): игры идут на встроенной.", "The dedicated graphics card is switched off by the laptop firmware (Eco mode): games run on the integrated GPU.", "A placa de vídeo dedicada está desligada pelo firmware do notebook (modo Eco): os jogos usam a integrada."), how))
        }
        Verdict::NoDriver(v) => (true, crate::tf!("Видеокарта {} найдена, но драйвер не загружен: игры идут на встроенной (проверь установку драйвера и `dmesg`).", "A {} graphics card was found but its driver is not loaded: games run on the integrated GPU (check the driver install and `dmesg`).", "Uma placa {} foi encontrada, mas o driver não está carregado: os jogos usam a integrada (verifique o driver e o `dmesg`).", v)),
        Verdict::NotInVulkan(v) => (true, crate::tf!("Видеокарта {} с драйвером есть, но в Vulkan её нет: проверь пакеты Vulkan для неё (vulkaninfo --summary).", "A {} graphics card with a driver is there, but Vulkan does not list it: check its Vulkan packages (vulkaninfo --summary).", "Uma placa {} com driver existe, mas o Vulkan não a lista: verifique os pacotes Vulkan (vulkaninfo --summary).", v)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// дерево sysfs: (адрес PCI, vendor, class, драйвер)
    fn tree(devs: &[(&str, &str, &str, Option<&str>)], asus: Option<&str>) -> std::path::PathBuf {
        let d = nemo_px::paths::private_tmp("nemo-gpu").unwrap();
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
        if let Some(v) = asus {
            let a = d.join("sys/devices/platform/asus-nb-wmi");
            std::fs::create_dir_all(&a).unwrap();
            std::fs::write(a.join("dgpu_disable"), format!("{v}\n")).unwrap();
        }
        d
    }

    const INTEL: (&str, &str, &str, Option<&str>) = ("0000:00:02.0", "0x8086", "0x030000", Some("i915"));

    #[test]
    fn this_laptop_in_eco_mode_is_named_as_such() {
        // как на этой машине: только Intel, прошивка выключила дискретную
        let d = tree(&[INTEL, ("0000:00:1f.3", "0x8086", "0x040300", Some("snd_hda_intel"))], Some("1"));
        let r = scan(&d);
        assert_eq!(r.gpus.len(), 1, "an audio device is not a graphics card");
        assert_eq!(r.asus_dgpu_disabled, Some(true));
        assert_eq!(verdict(&r, None), Verdict::OffByFirmware);
        let (bad, text) = message(&verdict(&r, None), true, false).unwrap();
        assert!(bad, "an off dedicated GPU is a warning");
        assert!(text.contains("dgpu_disable 0"), "the exact command is in the text: {text}");
        let (_, no_tool) = message(&Verdict::OffByFirmware, false, false).unwrap();
        assert!(!no_tool.contains("dgpu_disable"), "without asusctl the command is not offered: {no_tool}");
        // выключено ради батареи по выбору человека: не тревога, одна тихая строка
        let (bad, calm) = message(&Verdict::OffByFirmware, true, true).unwrap();
        assert!(!bad && calm.contains("dgpu_disable 0"), "{calm}");
        assert!(message(&Verdict::NoDriver("nvidia"), true, true).unwrap().0, "a missing driver stays a warning whatever was chosen");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_working_dedicated_card_is_fine_and_a_driverless_one_is_not() {
        let nv = ("0000:01:00.0", "0x10de", "0x030200", Some("nvidia"));
        let d = tree(&[INTEL, nv], Some("0"));
        let r = scan(&d);
        assert_eq!(r.asus_dgpu_disabled, Some(false));
        assert_eq!(verdict(&r, None), Verdict::Ok("nvidia"));
        assert_eq!(verdict(&r, Some(&["Intel(R) Graphics (RPL-P)".to_string(), "NVIDIA GeForce RTX 4060".to_string()])), Verdict::Ok("nvidia"));
        assert_eq!(verdict(&r, Some(&["Intel(R) Graphics (RPL-P)".to_string(), "llvmpipe".to_string()])), Verdict::NotInVulkan("nvidia"));
        assert!(message(&verdict(&r, None), true, false).is_none(), "nothing to say when it works");
        let d2 = tree(&[INTEL, ("0000:01:00.0", "0x10de", "0x030200", None)], None);
        assert_eq!(verdict(&scan(&d2), None), Verdict::NoDriver("nvidia"));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&d2);
    }

    #[test]
    fn one_card_machines_and_odd_files_do_not_alarm() {
        let d = tree(&[INTEL], None);
        assert_eq!(verdict(&scan(&d), None), Verdict::NoDiscrete);
        assert!(message(&Verdict::NoDiscrete, false, false).is_none());
        // две карты AMD (встроенная и дискретная) — дискретная есть; пустое дерево — не падаем
        let amd = tree(&[("0000:00:08.1", "0x1002", "0x030000", Some("amdgpu")), ("0000:03:00.0", "0x1002", "0x030000", Some("amdgpu"))], None);
        assert_eq!(verdict(&scan(&amd), None), Verdict::Ok("amd"));
        let empty = nemo_px::paths::private_tmp("nemo-gpu-empty").unwrap();
        assert_eq!(scan(&empty), Report::default());
        assert_eq!(verdict(&Report::default(), None), Verdict::NoDiscrete);
        for p in [d, amd, empty] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    #[test]
    fn vulkaninfo_names_are_read() {
        let s = "Devices:\n========\nGPU0:\n\tapiVersion         = 1.4.354\n\tdeviceName         = Intel(R) Graphics (RPL-P)\nGPU1:\n\tdeviceName         = llvmpipe (LLVM 23.1.5, 256 bits)\n";
        assert_eq!(vulkan_devices(s), vec!["Intel(R) Graphics (RPL-P)", "llvmpipe (LLVM 23.1.5, 256 bits)"]);
        assert!(vulkan_devices("nothing").is_empty());
    }
}
