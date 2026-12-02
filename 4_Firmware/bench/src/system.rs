// SOURCE: cyclops — 4_Firmware/bench/src/system.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! What the kernel says of the board, read from `/proc` and `/sys` — there is no `vcgencmd` in a
//! Buildroot image. Every path is under a root (`/` on the card, a fake tree in the tests), and
//! anything missing reads as unknown rather than failing: the measurement goes on and the results
//! say what could not be read.
//!
//! - SoC temperature: the thermal zone whose `type` is `cpu-thermal` (the Pi's `bcm2835_thermal`),
//!   else `thermal_zone0`, in millidegrees;
//! - CPU frequency: `cpufreq/policy0` — the four cores of the RP3A0 share one clock — its
//!   `cpuinfo_cur_freq` (what the clock driver reads back from the firmware), else
//!   `scaling_cur_freq` (what the governor asked for); `cpuinfo_max_freq`; the governor;
//! - under-voltage: the `rpi_volt` hwmon's `in0_lcrit_alarm` (driver `raspberrypi-hwmon`), set by
//!   the firmware when the supply sagged;
//! - the extent of the SD card image: the end of the last partition of `mmcblk0`.

use std::fs;
use std::path::{Path, PathBuf};

/// The board's files, under a root.
#[derive(Debug, Clone)]
pub struct System {
    root: PathBuf,
}

/// The temperature, frequency and supply at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Snapshot {
    /// SoC temperature, °C.
    pub temp_c: Option<f64>,
    /// Current CPU frequency, kHz.
    pub freq_khz: Option<u64>,
    /// Whether the firmware has seen an under-voltage.
    pub undervoltage: Option<bool>,
}

impl System {
    pub fn new(root: impl Into<PathBuf>) -> System {
        System { root: root.into() }
    }

    fn path(&self, absolute: &str) -> PathBuf {
        self.root.join(absolute.trim_start_matches('/'))
    }

    fn read(&self, absolute: &str) -> Option<String> {
        fs::read_to_string(self.path(absolute))
            .ok()
            .map(|text| text.trim().to_owned())
    }

    fn read_path(path: &Path) -> Option<String> {
        fs::read_to_string(path)
            .ok()
            .map(|text| text.trim().to_owned())
    }

    fn thermal_zone(&self) -> Option<PathBuf> {
        let dir = self.path("/sys/class/thermal");
        let mut zones: Vec<PathBuf> = fs::read_dir(&dir)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("thermal_zone"))
            })
            .collect();
        zones.sort();
        zones
            .iter()
            .find(|zone| Self::read_path(&zone.join("type")).as_deref() == Some("cpu-thermal"))
            .or_else(|| zones.first())
            .cloned()
    }

    /// SoC temperature, °C.
    pub fn temp_c(&self) -> Option<f64> {
        let zone = self.thermal_zone()?;
        let millidegrees: f64 = Self::read_path(&zone.join("temp"))?.parse().ok()?;
        Some(millidegrees / 1000.0)
    }

    fn cpufreq(&self, file: &str) -> Option<String> {
        self.read(&format!("/sys/devices/system/cpu/cpufreq/policy0/{file}"))
            .or_else(|| self.read(&format!("/sys/devices/system/cpu/cpu0/cpufreq/{file}")))
    }

    /// Current CPU frequency, kHz.
    pub fn freq_khz(&self) -> Option<u64> {
        self.cpufreq("cpuinfo_cur_freq")
            .or_else(|| self.cpufreq("scaling_cur_freq"))?
            .parse()
            .ok()
    }

    /// The highest CPU frequency, kHz.
    pub fn max_freq_khz(&self) -> Option<u64> {
        self.cpufreq("cpuinfo_max_freq")?.parse().ok()
    }

    /// The lowest CPU frequency, kHz.
    pub fn min_freq_khz(&self) -> Option<u64> {
        self.cpufreq("cpuinfo_min_freq")?.parse().ok()
    }

    /// The governor in force.
    pub fn governor(&self) -> Option<String> {
        self.cpufreq("scaling_governor")
    }

    /// The governors the kernel offers.
    pub fn governors(&self) -> Vec<String> {
        self.cpufreq("scaling_available_governors")
            .map(|list| list.split_whitespace().map(str::to_owned).collect())
            .unwrap_or_default()
    }

    /// Sets `governor` on every cpufreq policy; the policies set, or why not.
    pub fn set_governor(&self, governor: &str) -> Result<Vec<String>, String> {
        let dir = self.path("/sys/devices/system/cpu/cpufreq");
        let mut policies: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|error| format!("{}: {error}", dir.display()))?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("policy"))
            })
            .collect();
        policies.sort();
        if policies.is_empty() {
            return Err(format!("no cpufreq policy in {}", dir.display()));
        }
        let mut set = Vec::new();
        for policy in policies {
            let file = policy.join("scaling_governor");
            fs::write(&file, governor).map_err(|error| format!("{}: {error}", file.display()))?;
            set.push(
                policy
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            );
        }
        Ok(set)
    }

    /// Whether the firmware has seen an under-voltage since boot; `None` without the hwmon.
    pub fn undervoltage(&self) -> Option<bool> {
        let dir = self.path("/sys/class/hwmon");
        let mut hwmons: Vec<PathBuf> = fs::read_dir(&dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .collect();
        hwmons.sort();
        let hwmon = hwmons
            .iter()
            .find(|h| Self::read_path(&h.join("name")).as_deref() == Some("rpi_volt"))?;
        Some(Self::read_path(&hwmon.join("in0_lcrit_alarm"))? != "0")
    }

    /// Temperature, frequency and supply, now.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            temp_c: self.temp_c(),
            freq_khz: self.freq_khz(),
            undervoltage: self.undervoltage(),
        }
    }

    /// Seconds since the kernel started (`/proc/uptime`).
    pub fn uptime_s(&self) -> Option<f64> {
        self.read("/proc/uptime")?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    }

    /// The kernel's id of this boot (`/proc/sys/kernel/random/boot_id`), new at every boot.
    pub fn boot_id(&self) -> Option<String> {
        self.read("/proc/sys/kernel/random/boot_id")
            .filter(|id| !id.is_empty())
    }

    /// The arguments of process `pid` (`/proc/<pid>/cmdline`).
    pub fn cmdline(&self, pid: u32) -> Option<Vec<String>> {
        let bytes = fs::read(self.path(&format!("/proc/{pid}/cmdline"))).ok()?;
        Some(
            bytes
                .split(|&b| b == 0)
                .filter(|arg| !arg.is_empty())
                .map(|arg| String::from_utf8_lossy(arg).into_owned())
                .collect(),
        )
    }

    /// `/proc/version`.
    pub fn kernel(&self) -> Option<String> {
        self.read("/proc/version")
    }

    /// The CPU, from `/proc/cpuinfo`: how many, which part, the features line.
    pub fn cpu(&self) -> Option<String> {
        let info = self.read("/proc/cpuinfo")?;
        let value = |key: &str| {
            info.lines()
                .find(|line| line.split(':').next().map(str::trim) == Some(key))
                .and_then(|line| line.split_once(':'))
                .map(|(_, v)| v.trim().to_owned())
        };
        let count = info
            .lines()
            .filter(|line| line.starts_with("processor"))
            .count();
        let part = match value("CPU part").as_deref() {
            Some("0xd03") => "Cortex-A53 (part 0xd03)".to_owned(),
            Some(other) => format!("part {other}"),
            None => "part unknown".to_owned(),
        };
        Some(format!(
            "{count} × {part}, features: {}",
            value("Features").unwrap_or_else(|| "unknown".into())
        ))
    }

    /// Total memory, from `/proc/meminfo`.
    pub fn memory(&self) -> Option<String> {
        let info = self.read("/proc/meminfo")?;
        info.lines()
            .find(|line| line.starts_with("MemTotal:"))
            .map(|line| line.trim_start_matches("MemTotal:").trim().to_owned())
    }

    /// The end of the last partition of `disk` (`mmcblk0`), in bytes: the extent of the image
    /// written on the card, which has nothing past its last partition.
    pub fn image_extent_bytes(&self, disk: &str) -> Option<u64> {
        let dir = self.path(&format!("/sys/block/{disk}"));
        let mut end = None;
        for entry in fs::read_dir(&dir).ok()?.flatten() {
            let path = entry.path();
            let is_partition = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(disk));
            if !is_partition {
                continue;
            }
            let start: u64 = Self::read_path(&path.join("start"))?.parse().ok()?;
            let size: u64 = Self::read_path(&path.join("size"))?.parse().ok()?;
            let partition_end = (start + size) * 512;
            end = Some(end.map_or(partition_end, |e: u64| e.max(partition_end)));
        }
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("cyclops-bench-sys-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (path, text) in files {
            let path = root.join(path.trim_start_matches('/'));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        root
    }

    #[test]
    fn a_pi_like_tree_is_read() {
        let root = tree(
            "pi",
            &[
                ("/sys/class/thermal/thermal_zone0/type", "other\n"),
                ("/sys/class/thermal/thermal_zone0/temp", "20000\n"),
                ("/sys/class/thermal/thermal_zone1/type", "cpu-thermal\n"),
                ("/sys/class/thermal/thermal_zone1/temp", "47236\n"),
                (
                    "/sys/devices/system/cpu/cpufreq/policy0/cpuinfo_cur_freq",
                    "1000000\n",
                ),
                (
                    "/sys/devices/system/cpu/cpufreq/policy0/scaling_cur_freq",
                    "600000\n",
                ),
                (
                    "/sys/devices/system/cpu/cpufreq/policy0/cpuinfo_max_freq",
                    "1000000\n",
                ),
                (
                    "/sys/devices/system/cpu/cpufreq/policy0/scaling_governor",
                    "ondemand\n",
                ),
                (
                    "/sys/devices/system/cpu/cpufreq/policy0/scaling_available_governors",
                    "conservative ondemand userspace powersave performance schedutil \n",
                ),
                ("/sys/class/hwmon/hwmon0/name", "cpu_thermal\n"),
                ("/sys/class/hwmon/hwmon1/name", "rpi_volt\n"),
                ("/sys/class/hwmon/hwmon1/in0_lcrit_alarm", "0\n"),
                ("/proc/uptime", "9.84 30.01\n"),
                (
                    "/proc/cpuinfo",
                    "processor\t: 0\nFeatures\t: fp asimd evtstrm crc32 cpuid\nCPU part\t: 0xd03\n\nprocessor\t: 1\n",
                ),
                ("/proc/meminfo", "MemTotal:         427364 kB\n"),
                ("/proc/sys/kernel/random/boot_id", "b0\n"),
                ("/proc/77/cmdline", "/usr/bin/cyclops-bench\0run\0"),
                ("/sys/block/mmcblk0/mmcblk0p1/start", "1\n"),
                ("/sys/block/mmcblk0/mmcblk0p1/size", "65536\n"),
                ("/sys/block/mmcblk0/mmcblk0p2/start", "65537\n"),
                ("/sys/block/mmcblk0/mmcblk0p2/size", "524288\n"),
                ("/sys/block/mmcblk0/queue/x", "\n"),
            ],
        );
        let sys = System::new(&root);
        assert_eq!(sys.temp_c(), Some(47.236));
        assert_eq!(sys.freq_khz(), Some(1_000_000));
        assert_eq!(sys.max_freq_khz(), Some(1_000_000));
        assert_eq!(sys.governor().as_deref(), Some("ondemand"));
        assert!(sys.governors().contains(&"performance".to_owned()));
        assert_eq!(sys.undervoltage(), Some(false));
        assert_eq!(sys.uptime_s(), Some(9.84));
        assert_eq!(
            sys.cpu().unwrap(),
            "2 × Cortex-A53 (part 0xd03), features: fp asimd evtstrm crc32 cpuid"
        );
        assert_eq!(sys.memory().as_deref(), Some("427364 kB"));
        assert_eq!(sys.boot_id().as_deref(), Some("b0"));
        assert_eq!(
            sys.cmdline(77),
            Some(vec!["/usr/bin/cyclops-bench".to_owned(), "run".to_owned()])
        );
        assert_eq!(sys.cmdline(78), None);
        assert_eq!(
            sys.image_extent_bytes("mmcblk0"),
            Some((65537 + 524288) * 512)
        );
        assert_eq!(sys.set_governor("performance").unwrap(), vec!["policy0"]);
        assert_eq!(sys.governor().as_deref(), Some("performance"));
    }

    #[test]
    fn nothing_reads_as_unknown() {
        let sys = System::new(tree("empty", &[("/x", "")]));
        assert_eq!(sys.snapshot(), Snapshot::default());
        assert_eq!(sys.governor(), None);
        assert!(sys.governors().is_empty());
        assert!(sys.set_governor("performance").is_err());
        assert_eq!(sys.image_extent_bytes("mmcblk0"), None);
        assert_eq!(sys.cpu(), None);
    }
}
