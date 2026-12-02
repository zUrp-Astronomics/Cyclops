// SOURCE: cyclops — 4_Firmware/bench/src/phd2/procfs.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! What `/proc` says of a process and of the memory and CPU of the system, under a root (`/` on the
//! card, a tree of sample files in the tests). Anything unreadable reads as unknown: a process that
//! has ended, a file the kernel does not offer.
//!
//! - a process's CPU time: `utime` + `stime` of `/proc/<pid>/stat` (fields 14 and 15), in clock
//!   ticks — `USER_HZ`, 100 on Linux for arm64 as for every architecture the image could run on;
//! - its PSS: `Pss:` of `/proc/<pid>/smaps_rollup`, its own share of every page it maps, the
//!   shared libraries split between the processes that map them — the memory it costs;
//! - its VmHWM and VmRSS: `/proc/<pid>/status`, the peak of its resident memory since it started,
//!   and its resident memory now;
//! - the system: `MemAvailable`, `MemFree`, `MemTotal` of `/proc/meminfo`; the busy and total
//!   ticks of the `cpu` line of `/proc/stat` (idle and iowait are not busy).

use std::fs;
use std::path::PathBuf;

/// Clock ticks per second of `/proc/<pid>/stat` and `/proc/stat` (`USER_HZ`).
pub const USER_HZ: f64 = 100.0;

/// The readings of a process at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ProcessReading {
    /// `utime + stime`, ticks.
    pub cpu_ticks: Option<u64>,
    pub pss_kb: Option<u64>,
    pub hwm_kb: Option<u64>,
    pub rss_kb: Option<u64>,
}

/// The readings of the system at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SystemReading {
    pub mem_available_kb: Option<u64>,
    pub mem_free_kb: Option<u64>,
    pub mem_total_kb: Option<u64>,
    /// Ticks spent busy, all CPUs together.
    pub cpu_busy: Option<u64>,
    /// Ticks in all, all CPUs together.
    pub cpu_total: Option<u64>,
    /// The number of CPUs (`cpuN` lines of `/proc/stat`).
    pub cpus: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Proc {
    root: PathBuf,
}

/// The value in kB of the line starting with `key` in a `Key:   123 kB` file.
pub fn kb_field(text: &str, key: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
}

impl Proc {
    pub fn new(root: impl Into<PathBuf>) -> Proc {
        Proc { root: root.into() }
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.root.join(path.trim_start_matches('/'))).ok()
    }

    /// `utime + stime` of `pid`. The command name, in parentheses, may hold anything: the fields
    /// are counted after its last `)`.
    pub fn cpu_ticks(&self, pid: u32) -> Option<u64> {
        let stat = self.read(&format!("/proc/{pid}/stat"))?;
        let after = &stat[stat.rfind(')')? + 1..];
        // After the name: state (3), ppid (4) … utime (14), stime (15).
        let fields: Vec<&str> = after.split_whitespace().collect();
        let utime: u64 = fields.get(11)?.parse().ok()?;
        let stime: u64 = fields.get(12)?.parse().ok()?;
        Some(utime + stime)
    }

    pub fn process(&self, pid: u32) -> ProcessReading {
        let status = self.read(&format!("/proc/{pid}/status"));
        ProcessReading {
            cpu_ticks: self.cpu_ticks(pid),
            pss_kb: self
                .read(&format!("/proc/{pid}/smaps_rollup"))
                .and_then(|t| kb_field(&t, "Pss")),
            hwm_kb: status.as_deref().and_then(|t| kb_field(t, "VmHWM")),
            rss_kb: status.as_deref().and_then(|t| kb_field(t, "VmRSS")),
        }
    }

    pub fn system(&self) -> SystemReading {
        let meminfo = self.read("/proc/meminfo");
        let mut reading = SystemReading {
            mem_available_kb: meminfo.as_deref().and_then(|t| kb_field(t, "MemAvailable")),
            mem_free_kb: meminfo.as_deref().and_then(|t| kb_field(t, "MemFree")),
            mem_total_kb: meminfo.as_deref().and_then(|t| kb_field(t, "MemTotal")),
            ..SystemReading::default()
        };
        if let Some(stat) = self.read("/proc/stat") {
            if let Some(line) = stat.lines().find(|l| l.starts_with("cpu ")) {
                // user nice system idle iowait irq softirq steal (guest and guest_nice are in user).
                let ticks: Vec<u64> = line
                    .split_whitespace()
                    .skip(1)
                    .take(8)
                    .filter_map(|n| n.parse().ok())
                    .collect();
                if ticks.len() >= 4 {
                    let total: u64 = ticks.iter().sum();
                    let idle = ticks[3] + ticks.get(4).copied().unwrap_or(0);
                    reading.cpu_total = Some(total);
                    reading.cpu_busy = Some(total - idle);
                }
            }
            reading.cpus = Some(
                stat.lines()
                    .filter(|l| {
                        l.starts_with("cpu") && l.as_bytes().get(3).is_some_and(u8::is_ascii_digit)
                    })
                    .count(),
            );
        }
        reading
    }
}

/// The CPU a process used between two readings `seconds` apart, in % of one core.
pub fn process_cpu_pct(
    before: &ProcessReading,
    after: &ProcessReading,
    seconds: f64,
) -> Option<f64> {
    let (b, a) = (before.cpu_ticks?, after.cpu_ticks?);
    (seconds > 0.0 && a >= b).then(|| (a - b) as f64 / USER_HZ / seconds * 100.0)
}

/// The share of all the CPUs that was busy between two readings, in %.
pub fn system_cpu_pct(before: &SystemReading, after: &SystemReading) -> Option<f64> {
    let total = after.cpu_total?.checked_sub(before.cpu_total?)?;
    let busy = after.cpu_busy?.checked_sub(before.cpu_busy?)?;
    (total > 0).then(|| busy as f64 / total as f64 * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("cyclops-phd2-proc-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (path, text) in files {
            let path = root.join(path.trim_start_matches('/'));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        root
    }

    #[test]
    fn a_process_and_the_system_are_read_from_samples_of_the_pi() {
        let root = tree(
            "pi",
            &[
                (
                    "/proc/412/stat",
                    "412 (phd2.bin (x) y) S 400 412 400 0 -1 4194560 52344 0 12 0 1234 567 0 0 20 0 9 0 3021 612335616 31000 18446744073709551615\n",
                ),
                (
                    "/proc/412/smaps_rollup",
                    "00400000-ffffd000 ---p 00000000 00:00 0                                  [rollup]\nRss:              124000 kB\nPss:               98765 kB\nPss_Anon:          70000 kB\nShared_Clean:      30000 kB\n",
                ),
                (
                    "/proc/412/status",
                    "Name:\tphd2.bin\nVmPeak:\t  700000 kB\nVmHWM:\t  130500 kB\nVmRSS:\t  124000 kB\nThreads:\t9\n",
                ),
                (
                    "/proc/meminfo",
                    "MemTotal:         427364 kB\nMemFree:           98000 kB\nMemAvailable:     301234 kB\nBuffers:            1000 kB\n",
                ),
                (
                    "/proc/stat",
                    "cpu  1000 10 500 8000 100 5 5 0 0 0\ncpu0 250 2 125 2000 25 1 1 0 0 0\ncpu1 250 2 125 2000 25 1 1 0 0 0\ncpu2 250 3 125 2000 25 1 1 0 0 0\ncpu3 250 3 125 2000 25 2 2 0 0 0\nintr 1 2 3\nctxt 99\n",
                ),
            ],
        );
        let proc = Proc::new(&root);
        assert_eq!(
            proc.process(412),
            ProcessReading {
                cpu_ticks: Some(1234 + 567),
                pss_kb: Some(98765),
                hwm_kb: Some(130500),
                rss_kb: Some(124000),
            }
        );
        let sys = proc.system();
        assert_eq!(sys.mem_available_kb, Some(301234));
        assert_eq!(sys.mem_free_kb, Some(98000));
        assert_eq!(sys.mem_total_kb, Some(427364));
        assert_eq!(sys.cpu_total, Some(1000 + 10 + 500 + 8000 + 100 + 5 + 5));
        assert_eq!(sys.cpu_busy, Some(1000 + 10 + 500 + 5 + 5));
        assert_eq!(sys.cpus, Some(4));
        assert_eq!(proc.process(9999), ProcessReading::default());
    }

    #[test]
    fn rates_between_two_readings() {
        let a = ProcessReading {
            cpu_ticks: Some(100),
            ..Default::default()
        };
        let b = ProcessReading {
            cpu_ticks: Some(250),
            ..Default::default()
        };
        assert_eq!(process_cpu_pct(&a, &b, 1.0), Some(150.0));
        assert_eq!(process_cpu_pct(&a, &b, 2.0), Some(75.0));
        assert_eq!(process_cpu_pct(&b, &a, 1.0), None);
        assert_eq!(process_cpu_pct(&a, &ProcessReading::default(), 1.0), None);
        let s0 = SystemReading {
            cpu_busy: Some(100),
            cpu_total: Some(1000),
            ..Default::default()
        };
        let s1 = SystemReading {
            cpu_busy: Some(200),
            cpu_total: Some(1400),
            ..Default::default()
        };
        assert_eq!(system_cpu_pct(&s0, &s1), Some(25.0));
        assert_eq!(system_cpu_pct(&s1, &s1), None);
    }

    #[test]
    fn this_very_process_is_readable_on_linux() {
        let proc = Proc::new("/");
        let me = proc.process(std::process::id());
        assert!(
            me.cpu_ticks.is_some() && me.hwm_kb.is_some() && me.rss_kb.is_some(),
            "{me:?}"
        );
        let sys = proc.system();
        assert!(
            sys.mem_available_kb.is_some() && sys.cpu_total.is_some(),
            "{sys:?}"
        );
    }
}
