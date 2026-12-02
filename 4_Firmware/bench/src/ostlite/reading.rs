//! What `/proc` says at one moment: the system, and every process of user space (kernel threads
//! have no command line, and are skipped). Under a root, `/` on the card and a tree of sample
//! files in the tests; anything unreadable reads as unknown.
//!
//! - `PSS`, `anonymous`, from `/proc/<pid>/smaps_rollup` (`Pss:`, `Anonymous:`): what a process
//!   costs, shared pages split, and what no other process could share;
//! - `RSS`, `threads`, `VmHWM`, from `/proc/<pid>/status`;
//! - the CPU, `utime + stime` of `/proc/<pid>/stat`, compared between two readings;
//! - the name: `argv[0]`'s last component, but a module's worker is `ost-worker:<module>`, named
//!   by its `--module-worker-name=` argument — whatever the host executable (ost-worker, or
//!   qemu under qemu-user); and a program another one started under qemu-user, which runs as
//!   `qemu… -0 ARGV0 FILE ARGS…` (`ci/qemu-exec-preload.c`), is named by its `ARGV0`, as on the
//!   card (`ostsolverhost`, which a module's worker starts).

use std::fs;
use std::path::PathBuf;

use crate::phd2::procfs::{Proc, USER_HZ, kb_field};

/// What a process reads at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub pss_kb: Option<u64>,
    pub anon_kb: Option<u64>,
    pub rss_kb: Option<u64>,
    pub threads: Option<u64>,
    pub hwm_kb: Option<u64>,
    pub cpu_ticks: Option<u64>,
}

/// A process over a window: its last reading, and the CPU it used.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowProcess {
    pub process: Process,
    /// % of one core over the window; none for a process that did not live through it.
    pub cpu_pct: Option<f64>,
}

/// What the system reads at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct System {
    pub mem_total_kb: Option<u64>,
    pub mem_available_kb: Option<u64>,
    pub cma_total_kb: Option<u64>,
    pub cma_free_kb: Option<u64>,
    pub load: [Option<f64>; 3],
    pub uptime_s: Option<f64>,
}

/// The root the readings are made under.
#[derive(Debug, Clone)]
pub struct Reader {
    root: PathBuf,
}

/// The process's name for a page: `ost-worker:<module>` when it is a module's worker, else the
/// last component of `argv[0]` — of the `-0 ARGV0` qemu-user was given, when `argv[0]` is qemu's
/// and has one — `process` when the command line is empty.
pub fn name_of(cmdline: &[String]) -> String {
    for arg in cmdline {
        if let Some(module) = arg.strip_prefix("--module-worker-name=") {
            return format!("ost-worker:{module}");
        }
    }
    let last = |path: &str| path.rsplit('/').next().unwrap_or_default().to_owned();
    let argv0 = cmdline.first().map(|argv0| last(argv0)).unwrap_or_default();
    let named = if argv0.starts_with("qemu-") {
        cmdline
            .iter()
            .position(|arg| arg == "-0")
            .and_then(|at| cmdline.get(at + 1))
            .map(|argv0| last(argv0))
            .filter(|name| !name.is_empty())
    } else {
        None
    };
    match named {
        Some(name) => name,
        None if argv0.is_empty() => "process".to_owned(),
        None => argv0,
    }
}

impl Reader {
    pub fn new(root: impl Into<PathBuf>) -> Reader {
        Reader { root: root.into() }
    }

    fn path(&self, path: &str) -> PathBuf {
        self.root.join(path.trim_start_matches('/'))
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.path(path)).ok()
    }

    /// The system's memory, CMA, load and uptime.
    pub fn system(&self) -> System {
        let meminfo = self.read("/proc/meminfo");
        let kb = |key| meminfo.as_deref().and_then(|t| kb_field(t, key));
        let load_text = self.read("/proc/loadavg").unwrap_or_default();
        let mut words = load_text.split_whitespace();
        let mut next_load = || words.next().and_then(|w| w.parse::<f64>().ok());
        let load = [next_load(), next_load(), next_load()];
        System {
            mem_total_kb: kb("MemTotal"),
            mem_available_kb: kb("MemAvailable"),
            cma_total_kb: kb("CmaTotal"),
            cma_free_kb: kb("CmaFree"),
            load,
            uptime_s: self
                .read("/proc/uptime")
                .and_then(|t| t.split_whitespace().next()?.parse().ok()),
        }
    }

    /// The command line of `pid`, empty for a kernel thread.
    pub fn cmdline(&self, pid: u32) -> Vec<String> {
        fs::read(self.path(&format!("/proc/{pid}/cmdline")))
            .ok()
            .map(|bytes| {
                bytes
                    .split(|b| *b == 0)
                    .filter(|part| !part.is_empty())
                    .map(|part| String::from_utf8_lossy(part).into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn pids(&self) -> Vec<u32> {
        fs::read_dir(self.path("/proc"))
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|e| e.file_name().to_str()?.parse().ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// One process; `None` for a kernel thread or a process that is gone.
    pub fn process(&self, pid: u32) -> Option<Process> {
        let cmdline = self.cmdline(pid);
        if cmdline.is_empty() {
            return None;
        }
        let status = self.read(&format!("/proc/{pid}/status"));
        let rollup = self.read(&format!("/proc/{pid}/smaps_rollup"));
        let field = |key| status.as_deref().and_then(|t| kb_field(t, key));
        let rolled = |key| rollup.as_deref().and_then(|t| kb_field(t, key));
        Some(Process {
            pid,
            name: name_of(&cmdline),
            pss_kb: rolled("Pss"),
            anon_kb: rolled("Anonymous"),
            rss_kb: rolled("Rss").or_else(|| field("VmRSS")),
            threads: status.as_deref().and_then(threads_of),
            hwm_kb: field("VmHWM"),
            cpu_ticks: Proc::new(self.root.clone()).cpu_ticks(pid),
        })
    }

    /// Every process of user space, sorted by pid.
    pub fn processes(&self) -> Vec<Process> {
        let mut rows: Vec<Process> = self
            .pids()
            .into_iter()
            .filter_map(|pid| self.process(pid))
            .collect();
        rows.sort_by_key(|p| p.pid);
        rows
    }

    /// The pids whose command line carries `--module-worker-name=<module>`.
    pub fn workers(&self, module: &str) -> Vec<u32> {
        let wanted = format!("--module-worker-name={module}");
        let mut pids: Vec<u32> = self
            .pids()
            .into_iter()
            .filter(|&pid| self.cmdline(pid).contains(&wanted))
            .collect();
        pids.sort_unstable();
        pids
    }

    /// Whether something listens on TCP `port`, in `/proc/net/tcp` or `tcp6`.
    pub fn listening(&self, port: u16) -> bool {
        let wanted = format!("{port:04X}");
        ["/proc/net/tcp", "/proc/net/tcp6"].iter().any(|file| {
            self.read(file).is_some_and(|text| {
                text.lines().skip(1).any(|line| {
                    let mut fields = line.split_whitespace();
                    let local = fields.nth(1);
                    let state = fields.nth(1);
                    state == Some("0A")
                        && local.and_then(|l| l.rsplit(':').next()) == Some(wanted.as_str())
                })
            })
        })
    }
}

fn threads_of(status: &str) -> Option<u64> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("Threads:"))
        .and_then(|rest| rest.trim().parse().ok())
}

/// Each process of `after`, with the CPU it used since `before`, `seconds` apart (matched by pid).
pub fn over_window(before: &[Process], after: &[Process], seconds: f64) -> Vec<WindowProcess> {
    after
        .iter()
        .map(|p| {
            let cpu_pct = before.iter().find(|b| b.pid == p.pid).and_then(|b| {
                let (from, to) = (b.cpu_ticks?, p.cpu_ticks?);
                (seconds > 0.0 && to >= from)
                    .then(|| (to - from) as f64 / USER_HZ / seconds * 100.0)
            });
            WindowProcess {
                process: p.clone(),
                cpu_pct,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "cyclops-ostlite-read-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        for (path, text) in files {
            let path = root.join(path.trim_start_matches('/'));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        root
    }

    #[test]
    fn names_a_worker_by_its_module_and_a_program_by_its_file() {
        let args = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            name_of(&args(&[
                "/usr/bin/ost-worker",
                "--module-worker-name=Focus"
            ])),
            "ost-worker:Focus"
        );
        assert_eq!(
            name_of(&args(&[
                "qemu-aarch64-static",
                "--module-worker-name=Navigator"
            ])),
            "ost-worker:Navigator"
        );
        assert_eq!(name_of(&args(&["/usr/bin/indiserver", "-p"])), "indiserver");
        assert_eq!(name_of(&[]), "process");
        // What a module's worker starts for its solver, on the card and under qemu-user (the
        // exec of ci/qemu-exec-preload.c).
        assert_eq!(
            name_of(&args(&[
                "/usr/bin/ostsolverhost",
                "--logfile=/var/lib/x/media/Focus_solver.log"
            ])),
            "ostsolverhost"
        );
        assert_eq!(
            name_of(&args(&[
                "/usr/bin/qemu-aarch64-static",
                "-L",
                "/tmp/root",
                "-E",
                "LD_PRELOAD=cyclops-proof-qemu-exec-preload.so",
                "-0",
                "/tmp/root/usr/bin/ostsolverhost",
                "/tmp/root/usr/bin/ostsolverhost",
                "--logfile=/tmp/x/Focus_solver.log"
            ])),
            "ostsolverhost"
        );
        // qemu without -0 (ostserver, as the proof starts it) is qemu; -0 is qemu's alone.
        assert_eq!(
            name_of(&args(&[
                "qemu-aarch64-static",
                "-L",
                "/r",
                "/r/usr/bin/ostserver"
            ])),
            "qemu-aarch64-static"
        );
        assert_eq!(name_of(&args(&["/usr/bin/tail", "-0", "x"])), "tail");
    }

    #[test]
    fn reads_the_system_and_a_process_from_samples_of_the_pi() {
        let root = tree(
            "pi",
            &[
                (
                    "/proc/meminfo",
                    "MemTotal: 427364 kB\nMemFree: 98000 kB\nMemAvailable: 301234 kB\nCmaTotal: 65536 kB\nCmaFree: 61000 kB\n",
                ),
                ("/proc/loadavg", "0.75 0.50 0.25 1/73 412\n"),
                ("/proc/uptime", "123.45 400.00\n"),
                (
                    "/proc/412/cmdline",
                    "/usr/bin/ost-worker\0--module-worker-name=Focus\0",
                ),
                (
                    "/proc/412/status",
                    "Name:\tost-worker\nVmHWM:\t  90000 kB\nVmRSS:\t  80000 kB\nThreads:\t9\n",
                ),
                (
                    "/proc/412/smaps_rollup",
                    "00400000-ffffd000 ---p 00000000 00:00 0 [rollup]\nRss:     80000 kB\nPss:     61000 kB\nAnonymous:  40000 kB\n",
                ),
                (
                    "/proc/412/stat",
                    "412 (ost-worker) S 400 412 400 0 -1 4194560 52344 0 12 0 1234 567 0 0 20 0 9 0 3021 612335616 31000 18446744073709551615\n",
                ),
                ("/proc/413/cmdline", ""),
                (
                    "/proc/net/tcp",
                    "  sl  local_address rem_address   st\n   0: 0100007F:1F90 00000000:0000 0A\n",
                ),
                (
                    "/proc/net/tcp6",
                    "  sl  local_address rem_address   st\n   0: 00000000000000000000000000000000:2598 00000000000000000000000000000000:0000 0A\n",
                ),
            ],
        );
        let reader = Reader::new(&root);
        let system = reader.system();
        assert_eq!(system.mem_total_kb, Some(427364));
        assert_eq!(system.mem_available_kb, Some(301234));
        assert_eq!(system.cma_total_kb, Some(65536));
        assert_eq!(system.cma_free_kb, Some(61000));
        assert_eq!(system.load, [Some(0.75), Some(0.50), Some(0.25)]);
        assert_eq!(system.uptime_s, Some(123.45));
        let rows = reader.processes();
        assert_eq!(rows.len(), 1, "the kernel thread is skipped: {rows:?}");
        assert_eq!(
            rows[0],
            Process {
                pid: 412,
                name: "ost-worker:Focus".into(),
                pss_kb: Some(61000),
                anon_kb: Some(40000),
                rss_kb: Some(80000),
                threads: Some(9),
                hwm_kb: Some(90000),
                cpu_ticks: Some(1234 + 567),
            }
        );
        assert_eq!(reader.workers("Focus"), vec![412]);
        assert_eq!(reader.workers("Navigator"), Vec::<u32>::new());
        assert!(reader.listening(9624), "port 9624 (0x2598) in tcp6");
        assert!(reader.listening(8080));
        assert!(!reader.listening(80));
    }

    #[test]
    fn the_cpu_over_a_window_compares_the_same_pid_only() {
        let p = |pid, ticks| Process {
            pid,
            name: "x".into(),
            pss_kb: None,
            anon_kb: None,
            rss_kb: None,
            threads: None,
            hwm_kb: None,
            cpu_ticks: Some(ticks),
        };
        let before = vec![p(1, 100), p(3, 500)];
        let after = vec![p(1, 250), p(2, 40)];
        let rows = over_window(&before, &after, 2.0);
        assert_eq!(rows[0].cpu_pct, Some(75.0));
        assert_eq!(
            rows[1].cpu_pct, None,
            "pid 2 did not live through the window"
        );
    }
}
