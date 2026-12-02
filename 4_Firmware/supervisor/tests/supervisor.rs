// SOURCE: cyclops — 4_Firmware/supervisor/tests/supervisor.rs, the cases of the supervisor
// AUTHOR: engineer
// DATE: 2026-10-21
// STATUS: active
//
// The supervisor is its binary, a child process, on a configuration written for each test; the
// processes it supervises are `cyclops-supervisor-test-child`, built by the suite. What it does is
// read where it writes it, in its journal: the test binds the journal's socket, as syslogd does,
// and reads its lines as they come. Every wait is bounded in real time (BOUND): a block is a named
// failure, with the lines read so far. The hardware watchdog is a plain file the test reads: a feed
// is one byte `.`, the magic close a `V`.
//
// A signal the kernel refuses is not provoked on a host without a privilege: the cases of a refusal
// run the library's supervisor in the test — turned by it, or its `Supervisor::run` on a thread —,
// its signals sent by `Refusing`, the kernel's but refused (EPERM) while the test says so.
//
// No verdict depends on the machine's speed (#569, #648). What the supervisor judges on its clock
// — a run shorter than `stable_ms` or not, a start's delay, a grace, a signal's retry — a slower
// machine changes on the wall clock: a run of 30 ms seen dead a second late is a run that held.
// The cases that judge those durations turn the library's supervisor on the test's clock
// (`Bench::turned`, `Supervisor::turn_at`): it moves only when the test turns, never while a
// process that dies by itself is running — its death a real event the clock waits for —, so each
// of those durations is exact, the same on every machine. The other cases keep the wall clock
// for what it cannot redden: the wait of an event (BOUND), a window in which something must not
// happen, a duration that a slower machine only lengthens, measured from an instant before its
// start; the supervisor's freeze after three periods of silence, which its own lateness does not
// set off (it reads the beats waiting before it judges).

use std::io;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cyclops_messages::{Heartbeat, Message};
use cyclops_supervisor::{Config, Kernel, Signals, Supervisor};
use rustix::process::{Pid, Signal, kill_process};

const SUPERVISOR: &str = env!("CARGO_BIN_EXE_cyclops-supervisor");
const CHILD: &str = env!("CARGO_BIN_EXE_cyclops-supervisor-test-child");

/// The longest any expected line may take to come.
const BOUND: Duration = Duration::from_secs(10);

/// One step of the test's clock, in the cases turned on it: every delay of theirs is a multiple of
/// it, so that each one ends on a turn.
const STEP: Duration = Duration::from_millis(10);

/// The most the test's clock moves while the test waits for a line: past it, the line never comes.
const CLOCK_BOUND: Duration = Duration::from_secs(600);

/// A line of the journal, its prefix `<PRI>cyclops-supervisor[PID]: ` taken off, its PRI, and
/// when the test received it — on the test's clock, the instant of the turn that wrote it.
#[derive(Clone, Debug)]
struct Line {
    at: Instant,
    priority: Option<u8>,
    text: String,
}

impl Line {
    fn read(datagram: &[u8], at: Instant) -> Line {
        let text = String::from_utf8_lossy(datagram).to_string();
        let priority = text
            .strip_prefix('<')
            .and_then(|t| t.split_once('>'))
            .and_then(|(p, _)| p.parse().ok());
        let text = match text.split_once("]: ") {
            Some((_, rest)) => rest.to_string(),
            None => text,
        };
        Line { at, priority, text }
    }
}

/// The PRI of a line of severity `err`, facility `daemon`.
const ERR: Option<u8> = Some(3 * 8 + 3);

/// The test's signals: the kernel's, refused with EPERM while `refuse` is set, each send counted,
/// each signal the kernel took kept with its pid.
#[derive(Clone, Debug, Default)]
struct Refusing {
    refuse: Arc<AtomicBool>,
    sends: Arc<AtomicU64>,
    taken: Arc<Mutex<Vec<(i32, Signal)>>>,
}

impl Signals for Refusing {
    fn send(&mut self, pid: Pid, signal: Signal) -> io::Result<()> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        if self.refuse.load(Ordering::SeqCst) {
            return Err(io::Error::from_raw_os_error(1));
        }
        Kernel.send(pid, signal)?;
        self.taken
            .lock()
            .unwrap()
            .push((pid.as_raw_nonzero().get(), signal));
        Ok(())
    }
}

impl Refusing {
    fn refuse(&self, refuse: bool) {
        self.refuse.store(refuse, Ordering::SeqCst);
    }

    fn sends(&self) -> u64 {
        self.sends.load(Ordering::SeqCst)
    }

    /// A death is due: a pid the kernel took a SIGKILL for, or a SIGTERM unless `deaf` says it
    /// ignores it, still in /proc — alive, or dead and not reaped yet. The pids gone are
    /// forgotten, so that a pid used again is not taken for one of them.
    fn dying(&self, deaf: impl Fn(i32) -> bool) -> bool {
        let mut taken = self.taken.lock().unwrap();
        taken.retain(|(pid, _)| alive(u64::try_from(*pid).unwrap()));
        taken
            .iter()
            .any(|(pid, signal)| *signal == Signal::KILL || !deaf(*pid))
    }
}

/// What the bench supervises with.
enum Under {
    /// The binary, a child process.
    Binary(Child),
    /// The library's `Supervisor::run`, on a thread of the test, asked to stop by `stop`.
    Library {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<bool>>,
        signals: Refusing,
    },
    /// The library's supervisor, turned by the test (`Supervisor::turn_at`) on the test's clock,
    /// `now`. The clock moves a STEP a turn, but not while a real event is due: while one of the
    /// `young` runs (a process that dies by itself: its run takes no time of the clock however
    /// long the machine takes to see it end), nor while a process the kernel took a SIGKILL for,
    /// or a SIGTERM (but the `deaf`, which ignore it), is not reaped yet — nor while the test
    /// holds it (`held`).
    Turned {
        supervisor: Box<Supervisor<Refusing>>,
        signals: Refusing,
        now: Instant,
        young: Vec<String>,
        deaf: Vec<String>,
        held: bool,
        stop: bool,
        ended: bool,
    },
}

struct Bench {
    dir: PathBuf,
    journal: UnixDatagram,
    supervisor: Under,
    lines: Vec<Line>,
    read: usize,
    /// An instant before the supervisor was started.
    began: Instant,
}

/// A process of the configuration: name, the test child's arguments, its heartbeat period.
fn child(name: &str, args: &[&str], heartbeat_ms: Option<u64>) -> String {
    let mut all = vec!["--name", name];
    all.extend_from_slice(args);
    let args: Vec<String> = all.iter().map(|a| format!("{a:?}")).collect();
    let heartbeat = heartbeat_ms.map_or(String::new(), |ms| format!(r#", "heartbeat_ms": {ms}"#));
    format!(
        r#"{{"name": {name:?}, "program": {CHILD:?}, "args": [{}]{heartbeat}}}"#,
        args.join(", ")
    )
}

/// The same, with its fallback: `fallback`, a JSON object.
fn falling_back(entry: String, fallback: &str) -> String {
    let entry = entry.strip_suffix('}').unwrap();
    format!(r#"{entry}, "fallback": {fallback}}}"#)
}

/// The instants a test child wrote to `path` (`--mark-start`, `--mark-death`), BOUND at most for
/// the first.
fn marks(path: &Path) -> Vec<u128> {
    let deadline = Instant::now() + BOUND;
    loop {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if text.ends_with('\n') {
            return text.lines().map(|l| l.parse().unwrap()).collect();
        }
        assert!(Instant::now() < deadline, "nothing in {}", path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl Bench {
    /// Starts the supervisor on `processes` (JSON objects) and the other fields `extra` (JSON
    /// members, each followed by a comma).
    /// The test's directory: its sockets, its configuration, its files.
    fn dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("cyclops-sv-{tag}-{}", std::process::id()))
    }

    fn start(tag: &str, extra: &str, processes: &[String]) -> Bench {
        Bench::start_with(tag, extra, processes, &[])
    }

    /// The same, the empty `files` made in the test's directory before the supervisor starts.
    fn start_with(tag: &str, extra: &str, processes: &[String], files: &[&str]) -> Bench {
        let (dir, journal, config_path) = Bench::prepare(tag, extra, processes, files);
        let began = Instant::now();
        let supervisor = Command::new(SUPERVISOR).arg(&config_path).spawn().unwrap();
        Bench {
            dir,
            journal,
            supervisor: Under::Binary(supervisor),
            lines: Vec::new(),
            read: 0,
            began,
        }
    }

    /// The library's supervisor turned by the test on its clock, its signals `signals`; the
    /// processes named `young` die by themselves, the clock standing still while one of them runs
    /// (`Bench::young` changes it).
    fn turned(
        tag: &str,
        extra: &str,
        processes: &[String],
        young: &[&str],
        signals: &Refusing,
    ) -> Bench {
        let (dir, journal, config_path) = Bench::prepare(tag, extra, processes, &[]);
        // Each turn's lines are read as soon as it returns, all of them: none waits in the socket.
        journal.set_nonblocking(true).unwrap();
        let began = Instant::now();
        let cfg = Config::read(&config_path).unwrap();
        let supervisor = Supervisor::with_signals(cfg, signals.clone()).unwrap();
        Bench {
            dir,
            journal,
            supervisor: Under::Turned {
                supervisor: Box::new(supervisor),
                signals: signals.clone(),
                // Not before the supervisor was made: its first starts are due at once.
                now: Instant::now(),
                young: young.iter().map(ToString::to_string).collect(),
                deaf: Vec::new(),
                held: false,
                stop: false,
                ended: false,
            },
            lines: Vec::new(),
            read: 0,
            began,
        }
    }

    /// The same, but the library's supervisor on a thread, its signals `signals`.
    fn library(
        tag: &str,
        extra: &str,
        processes: &[String],
        files: &[&str],
        signals: &Refusing,
    ) -> Bench {
        let (dir, journal, config_path) = Bench::prepare(tag, extra, processes, files);
        let began = Instant::now();
        let cfg = Config::read(&config_path).unwrap();
        let supervisor = Supervisor::with_signals(cfg, signals.clone()).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let asked = Arc::clone(&stop);
        let thread = std::thread::spawn(move || supervisor.run(&asked));
        Bench {
            dir,
            journal,
            supervisor: Under::Library {
                stop,
                thread: Some(thread),
                signals: signals.clone(),
            },
            lines: Vec::new(),
            read: 0,
            began,
        }
    }

    /// The test's directory made anew, its journal bound, its configuration written.
    fn prepare(
        tag: &str,
        extra: &str,
        processes: &[String],
        files: &[&str],
    ) -> (PathBuf, UnixDatagram, PathBuf) {
        let dir = Bench::dir(tag);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for file in files {
            std::fs::write(dir.join(file), "").unwrap();
        }
        let journal_path = dir.join("log");
        let journal = UnixDatagram::bind(&journal_path).unwrap();
        journal
            .set_read_timeout(Some(Duration::from_millis(50)))
            .unwrap();
        let config = format!(
            r#"{{"socket": {:?}, "journal": {:?}, {extra} "processes": [{}]}}"#,
            dir.join("supervisor.sock"),
            journal_path,
            processes.join(", ")
        );
        let config_path = dir.join("supervisor.json");
        std::fs::write(&config_path, config).unwrap();
        (dir, journal, config_path)
    }

    fn socket(&self) -> PathBuf {
        self.dir.join("supervisor.sock")
    }

    /// Reads what the journal received, 50 ms at most for a first line; turned, one turn and every
    /// line it wrote.
    fn pull(&mut self) {
        if matches!(self.supervisor, Under::Turned { .. }) {
            return self.turn();
        }
        let mut buf = [0u8; 2048];
        if let Ok(n) = self.journal.recv(&mut buf) {
            self.lines.push(Line::read(&buf[..n], Instant::now()));
        }
    }

    /// One turn of the turned supervisor: its clock a STEP further unless it stands still, then
    /// the lines of the turn, at its instant. Standing still, the clock waits for a real event:
    /// the turn is followed by 5 ms of the wall clock.
    fn turn(&mut self) {
        let still = self.still();
        let Under::Turned {
            supervisor,
            now,
            stop,
            ended,
            ..
        } = &mut self.supervisor
        else {
            panic!("a turn of a supervisor the test does not turn");
        };
        if !still {
            *now += STEP;
        }
        if !*ended {
            *ended = supervisor.turn_at(*stop, *now);
        }
        let at = *now;
        let mut buf = [0u8; 2048];
        while let Ok(n) = self.journal.recv(&mut buf) {
            self.lines.push(Line::read(&buf[..n], at));
        }
        if still {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The turned supervisor's clock stands still: the test holds it, a young process runs, or a
    /// death is due.
    fn still(&self) -> bool {
        let Under::Turned {
            young,
            deaf,
            held,
            signals,
            ..
        } = &self.supervisor
        else {
            return false;
        };
        let deaf = |pid: i32| {
            deaf.iter().any(|name| {
                let head = format!("{name} started: pid {pid},");
                self.lines.iter().any(|l| l.text.starts_with(&head))
            })
        };
        *held || signals.dying(deaf) || young.iter().any(|name| self.running(name))
    }

    /// `name` runs, as its lines say: started more often than it exited or was stopped.
    fn running(&self, name: &str) -> bool {
        let lines = |what: &str| {
            let head = format!("{name} {what}: ");
            self.lines
                .iter()
                .filter(|l| l.text.starts_with(&head))
                .count()
        };
        lines("started") > lines("exited") + lines("stopped")
    }

    /// The turned supervisor's clock.
    fn now(&self) -> Instant {
        let Under::Turned { now, .. } = &self.supervisor else {
            panic!("the wall clock is not the test's");
        };
        *now
    }

    /// `name` dies by itself from now (`young`), or lives until the test makes it die.
    fn young(&mut self, name: &str, is_young: bool) {
        let Under::Turned { young, .. } = &mut self.supervisor else {
            panic!("young: a supervisor the test does not turn");
        };
        young.retain(|n| n != name);
        if is_young {
            young.push(name.to_string());
        }
    }

    /// `name` ignores SIGTERM: one taken does not stop the clock.
    fn deaf(&mut self, name: &str) {
        let Under::Turned { deaf, .. } = &mut self.supervisor else {
            panic!("deaf: a supervisor the test does not turn");
        };
        deaf.push(name.to_string());
    }

    /// The turned supervisor's clock held still, or let go.
    fn hold(&mut self, hold: bool) {
        let Under::Turned { held, .. } = &mut self.supervisor else {
            panic!("hold: a supervisor the test does not turn");
        };
        *held = hold;
    }

    /// The turned supervisor turned until its clock reads `at`, BOUND at most.
    fn until(&mut self, at: Instant) {
        let deadline = Instant::now() + BOUND;
        while self.now() < at {
            assert!(
                Instant::now() < deadline,
                "the test's clock not at {:?} from now within {BOUND:?}; the journal said:\n{}",
                at - self.now(),
                self.said()
            );
            self.pull();
        }
    }

    /// `name`, which lives until the test makes it die, made to exit by its `--exit-if` file: the
    /// clock held from the file's writing to its exit, the file removed then, before its next
    /// start. Its exit line.
    fn exit_by(&mut self, file: &Path, name: &str) -> Line {
        self.hold(true);
        std::fs::write(file, b"").unwrap();
        let exited = self.expect(&[&format!("{name} exited:")]);
        std::fs::remove_file(file).unwrap();
        self.hold(false);
        exited
    }

    /// The next line, from where the last `expect` stopped, that contains every one of `words`.
    fn expect(&mut self, words: &[&str]) -> Line {
        let deadline = Instant::now() + BOUND;
        let turned = matches!(self.supervisor, Under::Turned { .. });
        let clock_deadline = turned.then(|| self.now() + CLOCK_BOUND);
        loop {
            while self.read < self.lines.len() {
                let line = self.lines[self.read].clone();
                self.read += 1;
                if words.iter().all(|w| line.text.contains(w)) {
                    return line;
                }
            }
            assert!(
                Instant::now() < deadline,
                "no line with {words:?} within {BOUND:?}; the journal said:\n{}",
                self.said()
            );
            assert!(
                clock_deadline.is_none_or(|d| self.now() < d),
                "no line with {words:?} within {CLOCK_BOUND:?} of the test's clock; the journal said:\n{}",
                self.said()
            );
            self.pull();
        }
    }

    /// Every line received during `window`: of the wall clock, or turned, of the test's.
    fn listen(&mut self, window: Duration) {
        if matches!(self.supervisor, Under::Turned { .. }) {
            let at = self.now() + window;
            return self.until(at);
        }
        let until = Instant::now() + window;
        while Instant::now() < until {
            self.pull();
        }
    }

    /// `name`'s run under way, if one is, ended: BOUND at most.
    fn settle(&mut self, name: &str) {
        let deadline = Instant::now() + BOUND;
        while self.running(name) {
            assert!(
                Instant::now() < deadline,
                "{name} still runs after {BOUND:?}; the journal said:\n{}",
                self.said()
            );
            self.pull();
        }
    }

    /// The lines received so far taken as read: the next `expect` reads what comes after them.
    fn skip(&mut self) {
        self.read = self.lines.len();
    }

    fn said(&self) -> String {
        self.lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn count(&self, words: &[&str]) -> usize {
        self.lines
            .iter()
            .filter(|l| words.iter().all(|w| l.text.contains(w)))
            .count()
    }

    fn terminate(&mut self) {
        match &mut self.supervisor {
            Under::Binary(_) => {}
            Under::Library { stop, .. } => return stop.store(true, Ordering::SeqCst),
            Under::Turned { stop, .. } => return *stop = true,
        }
        self.signal(Signal::TERM);
    }

    fn signal(&self, signal: Signal) {
        let Under::Binary(supervisor) = &self.supervisor else {
            panic!("a signal to the library's supervisor");
        };
        kill_process(Pid::from_child(supervisor), signal).unwrap();
    }

    /// The bytes the supervisor wrote to the watchdog's file, `watchdog` in the test's directory.
    fn watchdog(&self) -> Vec<u8> {
        std::fs::read(self.dir.join("watchdog")).unwrap()
    }

    /// The watchdog fed during `window`: the bytes written to it then.
    fn fed_during(&mut self, window: Duration) -> usize {
        let before = self.watchdog().len();
        self.listen(window);
        self.watchdog().len() - before
    }

    /// The watchdog fed once more from now, however long the machine takes (BOUND at most).
    fn fed(&mut self) {
        let before = self.watchdog().len();
        let deadline = Instant::now() + BOUND;
        while self.watchdog().len() == before {
            assert!(
                Instant::now() < deadline,
                "the watchdog not fed within {BOUND:?}"
            );
            self.pull();
        }
    }

    /// The binary's supervisor stopped (SIGSTOP), as the kernel says (`/proc/PID/stat`, `T`),
    /// however long the machine takes (BOUND at most).
    fn stopped(&mut self) {
        let Under::Binary(supervisor) = &self.supervisor else {
            panic!("stopped: the library's supervisor");
        };
        let stat = PathBuf::from(format!("/proc/{}/stat", supervisor.id()));
        let deadline = Instant::now() + BOUND;
        loop {
            let text = std::fs::read_to_string(&stat).unwrap();
            let state = text.rsplit_once(") ").map(|(_, rest)| &rest[..1]);
            if state == Some("T") {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "not stopped within {BOUND:?}: {text}"
            );
            self.pull();
        }
    }

    /// The supervisor's exit, BOUND at most.
    fn exit(&mut self) -> ExitStatus {
        let deadline = Instant::now() + BOUND;
        loop {
            let Under::Binary(supervisor) = &mut self.supervisor else {
                panic!("the library's supervisor has no exit status: `ran`");
            };
            if let Some(status) = supervisor.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "the supervisor did not exit");
            self.pull();
        }
    }

    /// What the library's `Supervisor::run` returned, BOUND at most; turned, once its turn says
    /// its stop is over, whether it is the clean one, every process stopped — what `run` returns
    /// without a watchdog.
    fn ran(&mut self) -> bool {
        let deadline = Instant::now() + BOUND;
        loop {
            match &mut self.supervisor {
                Under::Library { thread, .. } => {
                    if thread.as_ref().is_some_and(JoinHandle::is_finished) {
                        return thread.take().unwrap().join().unwrap();
                    }
                }
                Under::Turned { ended: true, .. } => {
                    return self.count(&["stopped: every process stopped"]) == 1;
                }
                Under::Turned { .. } => {}
                Under::Binary(_) => panic!("the binary's supervisor has no return: `exit`"),
            }
            assert!(
                Instant::now() < deadline,
                "the supervisor's run did not end"
            );
            self.pull();
        }
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        // Turned: its signals taken again, its clock let go, so that its stop kills what it runs,
        // SIGKILL at the grace for what ignores SIGTERM.
        if let Under::Turned {
            signals,
            young,
            held,
            stop,
            ..
        } = &mut self.supervisor
        {
            signals.refuse(false);
            young.clear();
            *held = false;
            *stop = true;
            let deadline = Instant::now() + BOUND;
            while matches!(self.supervisor, Under::Turned { ended: false, .. })
                && Instant::now() < deadline
            {
                self.turn();
            }
        }
        match &mut self.supervisor {
            Under::Turned { .. } => {}
            Under::Binary(supervisor) => {
                if supervisor.try_wait().ok().flatten().is_none() {
                    let _ = kill_process(Pid::from_child(supervisor), Signal::TERM);
                    let deadline = Instant::now() + BOUND;
                    while supervisor.try_wait().ok().flatten().is_none()
                        && Instant::now() < deadline
                    {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    let _ = supervisor.kill();
                    let _ = supervisor.wait();
                }
            }
            // Its signals taken again, so that its stop kills what it runs.
            Under::Library {
                stop,
                thread,
                signals,
            } => {
                signals.refuse(false);
                stop.store(true, Ordering::SeqCst);
                let deadline = Instant::now() + BOUND;
                while thread.as_ref().is_some_and(|t| !t.is_finished()) && Instant::now() < deadline
                {
                    std::thread::sleep(Duration::from_millis(20));
                }
                if let Some(t) = thread.take().filter(JoinHandle::is_finished) {
                    let _ = t.join();
                }
            }
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The number after `key` in `text`: `pid 123` → 123.
fn number_after(text: &str, key: &str) -> u64 {
    let rest = &text[text
        .find(key)
        .unwrap_or_else(|| panic!("{key:?} in {text:?}"))
        + key.len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits
        .parse()
        .unwrap_or_else(|_| panic!("a number after {key:?} in {text:?}"))
}

fn alive(pid: u64) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Case 1: a process that beats is left alone — and one that does not beat, watched for its death
/// only, too. Each gets the supervisor's two arguments or not, as its configuration says: the test
/// child exits otherwise.
#[test]
fn a_process_that_beats_is_left_alone() {
    let mut bench = Bench::start(
        "alone",
        "",
        &[child("a", &[], Some(100)), child("q", &["--quiet"], None)],
    );
    let a = number_after(
        &bench
            .expect(&[
                "a started",
                "heartbeat every 100 ms, frozen after 300 ms without",
            ])
            .text,
        "pid ",
    );
    bench.expect(&["a beats: pid", "period announced 100 ms"]);
    bench.read = 0;
    let q = number_after(&bench.expect(&["q started", "no heartbeat"]).text, "pid ");
    // Twenty periods: a supervisor that misread the beats would have stopped it six times.
    bench.listen(Duration::from_secs(2));
    // No watchdog named: none opened, and not a word of one.
    for word in [
        "exited:", "frozen:", "stopped:", "SIGTERM", "ignored", "watchdog",
    ] {
        assert_eq!(bench.count(&[word]), 0, "{word}:\n{}", bench.said());
    }
    assert_eq!(bench.count(&["started"]), 2, "{}", bench.said());
    assert!(alive(a) && alive(q));
}

/// Case 2: a dead process is started again, after a delay that doubles at each short run up to its
/// cap; a run that lasted `stable_ms` resets it. The one that does not hold is marked, once, and
/// the mark is lifted when a run lasts. On the test's clock: each delay, each run's length, exact.
#[test]
fn a_dead_process_is_restarted_with_backoff() {
    let dir = Bench::dir("backoff");
    let (recovered, steady_dies) = (dir.join("recovered"), dir.join("steady-dies"));
    let (recovered_arg, steady_dies_arg) = (
        recovered.display().to_string(),
        steady_dies.display().to_string(),
    );
    let mut bench = Bench::turned(
        "backoff",
        r#""restart_first_ms": 100, "restart_max_ms": 400, "stable_ms": 1000, "unstable_after": 3,"#,
        &[
            child("flappy", &["--quiet", "--exit-after-ms", "30"], None),
            // It lives until the test makes it exit, 1.2 s of the clock after its start.
            child("steady", &["--quiet", "--exit-if", &steady_dies_arg], None),
            child(
                "recovers",
                &[
                    "--quiet",
                    "--exit-after-ms",
                    "30",
                    "--unless",
                    &recovered_arg,
                ],
                None,
            ),
        ],
        &["flappy", "recovers"],
        &Refusing::default(),
    );
    let mut starts = vec![bench.expect(&["flappy started", "run 1"]).at];
    let mut exits = Vec::new();
    let mut delays = Vec::new();
    for run in 2..=6 {
        let exited = bench.expect(&["flappy exited: exit status: 1"]);
        delays.push(number_after(&exited.text, "restart in "));
        exits.push(exited.at);
        starts.push(bench.expect(&["flappy started", &format!("run {run};")]).at);
    }
    assert_eq!(delays, [100, 200, 400, 400, 400], "{}", bench.said());
    for (k, delay) in delays.iter().enumerate() {
        // Started again the delay after its death, to the turn: neither sooner nor later.
        assert_eq!(
            starts[k + 1] - exits[k],
            Duration::from_millis(*delay),
            "start {}, the delay {delay} ms",
            k + 2
        );
    }
    // Its lines are among flappy's: read from the start. Each of its runs held past `stable_ms`
    // (1.2 s at least): its count back at zero each time, the first delay each time.
    bench.read = 0;
    let first = bench.expect(&["steady started", "run 1;"]).at;
    bench.until(first + Duration::from_millis(1_200));
    let exited = bench.exit_by(&steady_dies, "steady");
    assert!(
        exited.text.contains("restart in 100 ms") && number_after(&exited.text, "after ") >= 1_200,
        "{}",
        exited.text
    );
    let second = bench.expect(&["steady started", "run 2;"]).at;
    assert_eq!(second - exited.at, Duration::from_millis(100));
    bench.until(second + Duration::from_millis(1_200));
    let exited = bench.exit_by(&steady_dies, "steady");
    assert!(
        exited.text.contains("after 1200 ms; restart in 100 ms"),
        "{}",
        exited.text
    );
    assert_eq!(
        bench.count(&["flappy does not hold: 3 runs in a row shorter than 1000 ms"]),
        1,
        "{}",
        bench.said()
    );
    assert_eq!(
        bench.count(&["steady does not hold"]),
        0,
        "{}",
        bench.said()
    );

    bench.read = 0;
    bench.expect(&["recovers does not hold: 3 runs"]);
    // Let live from its next start: written while it does not run, its run under way dead first.
    bench.settle("recovers");
    std::fs::write(&recovered, b"").unwrap();
    bench.young("recovers", false);
    bench.skip();
    let lives = bench.expect(&["recovers started"]).at;
    let lifted = bench.expect(&["recovers holds again: running for 1000 ms"]);
    // Lifted when its run reaches `stable_ms`, to the turn.
    assert_eq!(lifted.at - lives, Duration::from_millis(1_000));
    assert_eq!(
        bench.count(&["recovers does not hold"]),
        1,
        "{}",
        bench.said()
    );
}

/// Case 3: a process alive that no longer beats is frozen: SIGTERM, reaped, started again.
#[test]
fn a_frozen_process_is_killed_then_restarted() {
    let mut bench = Bench::start("frozen", "", &[child("f", &["--beats", "3"], Some(100))]);
    let first = number_after(&bench.expect(&["f started", "run 1;"]).text, "pid ");
    bench.expect(&["f beats"]);
    let frozen = bench.expect(&["f frozen: no heartbeat for", "(3 periods of 100 ms)"]);
    assert!(number_after(&frozen.text, "no heartbeat for ") >= 300);
    assert_eq!(number_after(&frozen.text, "SIGTERM to pid "), first);
    bench.expect(&["f stopped: signal: 15", "restart in 1000 ms"]);
    let second = number_after(&bench.expect(&["f started", "run 2;"]).text, "pid ");
    assert_ne!(first, second);
    assert!(!alive(first), "the frozen one is gone");
    bench.expect(&["f beats", &format!("pid {second}")]);
}

/// Case 4: a program that is not there is journaled and tried again at a bounded pace; the other
/// processes start and run.
#[test]
fn an_absent_program_is_journaled_and_retried_at_a_bounded_pace() {
    let mut bench = Bench::start(
        "absent",
        r#""restart_first_ms": 100, "restart_max_ms": 300,"#,
        &[
            r#"{"name": "ghost", "program": "/nonexistent/cyclops-ghost", "heartbeat_ms": 100}"#
                .to_string(),
            child("a", &[], Some(100)),
        ],
    );
    bench.expect(&["ghost cannot start: /nonexistent/cyclops-ghost"]);
    bench.expect(&["a started"]);
    bench.expect(&["a beats"]);
    // Its fifth try, however long the machine takes to get there (BOUND at most); then two
    // seconds more, in which "a" must go on, and "ghost" go on at its pace.
    bench.expect(&["ghost does not hold: 5 runs"]);
    bench.listen(Duration::from_secs(2));
    let tries: Vec<&Line> = bench
        .lines
        .iter()
        .filter(|l| l.text.contains("ghost cannot start"))
        .collect();
    let delays: Vec<u64> = tries
        .iter()
        .map(|l| number_after(&l.text, "next attempt in "))
        .collect();
    assert_eq!(&delays[..3], [100, 200, 300], "{}", bench.said());
    assert!(delays[3..].iter().all(|d| *d == 300), "{delays:?}");
    // 100, 200, then 300 ms between two tries at least, so no more than 3 + elapsed / 300 ms of
    // them: a bound of the code's pace, which a slower machine keeps all the more — elapsed from
    // an instant before the supervisor started to the last try's line received, never shorter
    // than the tries' span however late the test reads a line.
    let elapsed = tries.last().unwrap().at - bench.began;
    let most = 3 + elapsed.as_millis() / 300;
    assert!(tries.len() >= 5, "{} tries in {elapsed:?}", tries.len());
    assert!(
        tries.len() as u128 <= most,
        "{} tries in {elapsed:?}",
        tries.len()
    );
    assert_eq!(
        bench.count(&["ghost does not hold: 5 runs"]),
        1,
        "{}",
        bench.said()
    );
    for word in ["a exited:", "a frozen:", "a stopped:"] {
        assert_eq!(bench.count(&[word]), 0, "{}", bench.said());
    }
}

fn heartbeat(publisher: &str, pid: u32) -> Vec<u8> {
    Message::Heartbeat(Heartbeat {
        publisher: publisher.to_string(),
        pid,
        seq: 1,
        at_ns: 1,
        period_ns: 100_000_000,
    })
    .to_line()
}

/// Case 5: datagrams that are not heartbeats, and heartbeats of an unknown — a publisher not in
/// the configuration, or a pid that is not its current child's — are ignored and counted, and kill
/// nobody; nor do they keep alive a process that no longer beats. A period announced otherwise is
/// journaled once, counted, and the configured one judges.
#[test]
fn malformed_and_unknown_heartbeats_are_ignored_and_counted() {
    let mut bench = Bench::start(
        "unknown",
        r#""report_ms": 300,"#,
        &[
            child("a", &["--announce-ms", "250"], Some(100)),
            child("f", &["--beats", "2"], Some(100)),
        ],
    );
    let a = number_after(
        &bench.expect(&["a beats", "period announced 250 ms"]).text,
        "pid ",
    );
    bench.expect(&["f beats"]);
    let peer = UnixDatagram::unbound().unwrap();
    let to = bench.socket();
    for datagram in [
        b"not json".to_vec(),
        br#"{"type": "nope"}"#.to_vec(),
        vec![b'x'; 2_000],
        heartbeat("ghost", 1),
    ] {
        peer.send_to(&datagram, &to).unwrap();
    }
    // "f" no longer beats: someone else's heartbeats in its name, every 50 ms, do not keep it.
    let mut impostor = 0;
    let deadline = Instant::now() + BOUND;
    while bench.count(&["f frozen"]) == 0 {
        assert!(
            Instant::now() < deadline,
            "f never frozen:\n{}",
            bench.said()
        );
        peer.send_to(&heartbeat("f", 1), &to).unwrap();
        impostor += 1;
        bench.listen(Duration::from_millis(50));
    }
    let unknown = 1 + impostor;
    bench.expect(&[
        "counters: malformed 3,",
        &format!("unknown {unknown},"),
        "period announced differently",
    ]);
    assert_eq!(
        bench.count(&["ignored: a datagram that is not a heartbeat"]),
        1,
        "{}",
        bench.said()
    );
    assert_eq!(
        bench.count(&["ignored: a heartbeat of an unknown, publisher \"ghost\" pid 1"]),
        1,
        "{}",
        bench.said()
    );
    assert_eq!(
        bench.count(&["a announces a period of 250 ms, configured 100 ms"]),
        1,
        "{}",
        bench.said()
    );
    for word in ["a exited:", "a frozen:", "a stopped:"] {
        assert_eq!(bench.count(&[word]), 0, "{}", bench.said());
    }
    assert!(alive(a));
    let reported = bench.expect(&["counters:"]);
    assert!(number_after(&reported.text, "period announced differently ") >= 2);
}

/// Case 6: SIGTERM to the supervisor stops each of its processes, SIGTERM first, then the
/// supervisor itself, status 0.
#[test]
fn sigterm_stops_every_process_then_the_supervisor() {
    let mut bench = Bench::start(
        "sigterm",
        "",
        &[
            child("a", &[], Some(100)),
            child("b", &[], Some(100)),
            child("q", &["--quiet"], None),
        ],
    );
    let pids: Vec<u64> = ["a started", "b started", "q started"]
        .iter()
        .map(|w| number_after(&bench.expect(&[w]).text, "pid "))
        .collect();
    bench.read = 0;
    bench.expect(&["a beats"]);
    bench.read = 0;
    bench.expect(&["b beats"]);
    bench.terminate();
    bench.expect(&["stopping: SIGTERM received; SIGTERM to 3 processes, SIGKILL after 2000 ms"]);
    for name in ["a", "b", "q"] {
        bench.read = 0;
        bench.expect(&[&format!("{name} stopped: signal: 15")]);
    }
    bench.expect(&["stopped: every process stopped"]);
    let status = bench.exit();
    assert!(status.success(), "{status}");
    assert!(pids.iter().all(|p| !alive(*p)), "{pids:?}");
    assert_eq!(bench.count(&["started"]), 3, "none started again");
}

/// Case 7: a process that ignores SIGTERM is killed by SIGKILL at the delay — when it is frozen,
/// and when the supervisor stops.
#[test]
fn a_process_that_ignores_sigterm_is_killed_at_the_delay() {
    let grace = 500;
    let mut bench = Bench::start(
        "deaf",
        &format!(r#""stop_grace_ms": {grace}, "restart_first_ms": 100,"#),
        &[
            child("deaf", &["--ignore-term"], Some(100)),
            child("numb", &["--ignore-term", "--beats", "3"], Some(100)),
        ],
    );
    let deaf = number_after(&bench.expect(&["deaf started"]).text, "pid ");
    bench.read = 0;
    let numb = number_after(&bench.expect(&["numb started", "run 1;"]).text, "pid ");
    bench.expect(&["numb frozen"]);
    let killed = bench.expect(&[
        "numb ignored SIGTERM for",
        &format!("SIGKILL to pid {numb}"),
    ]);
    // No sooner than the grace, on the supervisor's own measure, which a slower machine only
    // lengthens; how much later is the machine's (on the test's clock: case 16, to the turn).
    let after = number_after(&killed.text, "ignored SIGTERM for ");
    assert!(after >= grace, "SIGKILL {after} ms after SIGTERM");
    bench.expect(&["numb stopped: signal: 9"]);
    bench.expect(&["numb started", "run 2;"]);
    assert!(!alive(numb));

    bench.terminate();
    bench.read = 0;
    let killed = bench.expect(&[
        "deaf ignored SIGTERM for",
        &format!("SIGKILL to pid {deaf}"),
    ]);
    // No sooner than the grace, on the supervisor's own measure, which a slower machine only
    // lengthens; how much later is the machine's (on the test's clock: case 16, to the turn).
    let after = number_after(&killed.text, "ignored SIGTERM for ");
    assert!(after >= grace, "SIGKILL {after} ms after SIGTERM");
    bench.expect(&["deaf stopped: signal: 9"]);
    bench.expect(&["stopped: every process stopped"]);
    assert!(bench.exit().success());
    assert!(!alive(deaf));
}

/// The watchdog of these cases: `watchdog` in the test's directory, a plain file, 2 s.
fn watchdog_config(tag: &str) -> String {
    format!(
        r#""watchdog": {{"device": {:?}, "timeout_s": 2}},"#,
        Bench::dir(tag).join("watchdog")
    )
}

/// Case 8: the watchdog is fed by the loop's turn and by nothing else — one byte a turn, and not
/// one while no turn runs, however long. The supervisor is the library's, its turns played by
/// the test: a feed from a thread or a timer would write while the test does not turn it.
/// Dropped without its clean stop, it does not disarm the watchdog.
#[test]
fn the_watchdog_is_fed_by_the_turn_and_by_nothing_else() {
    let dir = Bench::dir("wd-turn");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let device = dir.join("watchdog");
    std::fs::write(&device, "").unwrap();
    let config = format!(
        r#"{{"socket": {:?}, "journal": {:?}, {} "processes": [{}]}}"#,
        dir.join("supervisor.sock"),
        dir.join("log"),
        watchdog_config("wd-turn"),
        // It ends by itself: a failed assertion leaves no process behind, holding the test's output.
        child("q", &["--quiet", "--exit-after-ms", "10000"], None)
    );
    let mut supervisor = Supervisor::new(Config::parse(config.as_bytes()).unwrap()).unwrap();
    let fed = || std::fs::metadata(&device).unwrap().len();
    assert_eq!(fed(), 0, "armed: nothing written yet");
    for turns in 1..=5 {
        supervisor.turn(false);
        assert_eq!(fed(), turns, "one feed a turn");
    }
    // Twelve TICKs and more without a turn.
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(fed(), 5, "fed while no turn ran");
    supervisor.turn(false);
    assert_eq!(fed(), 6);
    let deadline = Instant::now() + BOUND;
    while !supervisor.turn(true) {
        assert!(Instant::now() < deadline, "the child did not stop");
        supervisor.wait();
    }
    drop(supervisor);
    let written = std::fs::read(&device).unwrap();
    assert!(
        written.iter().all(|b| *b == b'.'),
        "dropped, not stopped by `run`: no V: {written:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Case 9: the binary feeds its watchdog while it runs; frozen (SIGSTOP), it no longer does, and
/// does again once it runs (SIGCONT); its clean stop on SIGTERM disarms it, the V last, after
/// every process stopped.
#[test]
fn a_frozen_supervisor_no_longer_feeds_the_watchdog_and_sigterm_disarms_it() {
    let mut bench = Bench::start_with(
        "wd-frozen",
        &watchdog_config("wd-frozen"),
        &[child("q", &["--quiet"], None)],
        &["watchdog"],
    );
    let armed = bench.expect(&["watchdog armed:", "timeout 2 s"]);
    assert!(
        armed
            .text
            .contains("not read back (not a character device): unverified"),
        "{}",
        armed.text
    );
    bench.expect(&["q started"]);
    bench.fed();
    bench.signal(Signal::STOP);
    // Stopped once the kernel says so: a write under way when the signal came is done by then.
    bench.stopped();
    assert_eq!(
        bench.fed_during(Duration::from_millis(600)),
        0,
        "fed while the supervisor is frozen"
    );
    bench.signal(Signal::CONT);
    bench.fed();
    bench.terminate();
    bench.expect(&["stopped: every process stopped"]);
    bench.expect(&["watchdog disarmed: V written to", "the magic close"]);
    let status = bench.exit();
    assert!(status.success(), "{status}");
    let written = bench.watchdog();
    assert_eq!(written.last(), Some(&b'V'), "the magic close last");
    assert_eq!(written.iter().filter(|b| **b == b'V').count(), 1);
}

/// Case 10: SIGINT is a clean stop like SIGTERM, and disarms the watchdog; SIGKILL is a death,
/// and leaves it armed: no V.
#[test]
fn sigint_disarms_the_watchdog_and_sigkill_leaves_it_armed() {
    let mut bench = Bench::start_with(
        "wd-sigint",
        &watchdog_config("wd-sigint"),
        &[child("q", &["--quiet"], None)],
        &["watchdog"],
    );
    bench.expect(&["watchdog armed:"]);
    bench.expect(&["q started"]);
    bench.signal(Signal::INT);
    bench.expect(&["watchdog disarmed"]);
    assert!(bench.exit().success());
    assert_eq!(bench.watchdog().last(), Some(&b'V'));
    drop(bench);

    let mut bench = Bench::start_with(
        "wd-sigkill",
        &watchdog_config("wd-sigkill"),
        // It outlives the supervisor killed: it ends by itself, whatever the test does.
        &[child("q", &["--quiet", "--exit-after-ms", "10000"], None)],
        &["watchdog"],
    );
    bench.expect(&["watchdog armed:"]);
    let q = number_after(&bench.expect(&["q started"]).text, "pid ");
    bench.fed();
    bench.signal(Signal::KILL);
    let status = bench.exit();
    assert!(!status.success(), "{status}");
    let written = bench.watchdog();
    assert!(
        !written.is_empty() && !written.contains(&b'V'),
        "{written:?}"
    );
    // Its process outlives it (the limit the watchdog answers for): the test stops it now.
    let _ = kill_process(
        Pid::from_raw(i32::try_from(q).unwrap()).unwrap(),
        Signal::KILL,
    );
}

/// Case 11: a watchdog named that cannot be armed — absent, or a file that cannot be opened for
/// writing — is a refusal to start: the reason in the journal, status 1, no process started.
#[test]
fn a_watchdog_that_cannot_be_armed_is_a_refusal_to_start() {
    for (tag, device, reason) in [
        ("wd-absent", "absent", "No such file or directory"),
        ("wd-unwritable", ".", "cannot be opened"),
    ] {
        let path = Bench::dir(tag).join(device);
        let mut bench = Bench::start(
            tag,
            &format!(r#""watchdog": {{"device": {path:?}, "timeout_s": 2}},"#),
            &[child("q", &["--quiet"], None)],
        );
        let line = bench.expect(&[
            "not started: the watchdog",
            "is configured and cannot be armed",
        ]);
        assert!(line.text.contains(reason), "{tag}: {}", line.text);
        let status = bench.exit();
        assert_eq!(status.code(), Some(1), "{tag}: {status}");
        assert_eq!(bench.count(&["q started"]), 0, "{tag}: {}", bench.said());
        assert_eq!(bench.count(&["supervising"]), 0, "{tag}: {}", bench.said());
    }
}

/// Case 12: the fallback (contract § 7). The process that declares it does not hold — `unstable_after`
/// short runs in a row: it and the processes the fallback stops are stopped for good, and its
/// replacement, held in reserve until then, starts only once every one of them is dead and reaped.
/// The one that lives is stopped by the sequence of § 7: it lingers 500 ms after SIGTERM, then
/// writes the instant of its death, its last act; the replacement writes the instant of its start,
/// its first: the second comes after the first. One `err` line says who does not hold, who is
/// stopped and who is started. Nothing replaced is started again, over several backoffs, and the
/// process the fallback does not name runs on, untouched. On the test's clock: the short runs are
/// short on every machine, and the 500 ms of the one that lingers after its SIGTERM not taken for
/// its grace.
#[test]
fn the_fallback_starts_its_replacement_once_what_it_replaces_is_reaped() {
    let dir = Bench::dir("fallback");
    let (death, start) = (dir.join("death"), dir.join("start"));
    let (death_arg, start_arg) = (death.display().to_string(), start.display().to_string());
    let mut bench = Bench::turned(
        "fallback",
        r#""restart_first_ms": 100, "restart_max_ms": 400, "stable_ms": 1000, "unstable_after": 3,"#,
        &[
            falling_back(
                child("liaison", &["--quiet", "--exit-after-ms", "30"], None),
                r#"{"stop": ["shc"], "start": ["shc-serial"]}"#,
            ),
            // Its death watched, not its heartbeat: beats of the wall clock would be judged on
            // the test's, and its silence would be the machine's speed.
            child("collector", &["--quiet"], None),
            child(
                "shc",
                &["--quiet", "--linger-ms", "500", "--mark-death", &death_arg],
                None,
            ),
            child("shc-serial", &["--quiet", "--mark-start", &start_arg], None),
        ],
        &["liaison"],
        &Refusing::default(),
    );
    bench.expect(&[
        "supervising 4 processes (liaison, collector, shc, shc-serial)",
        "in reserve: shc-serial; fallbacks: liaison replaced by shc-serial (stopping liaison, shc)",
    ]);
    let shc = number_after(&bench.expect(&["shc started", "run 1;"]).text, "pid ");
    bench.read = 0;
    let collector = number_after(&bench.expect(&["collector started"]).text, "pid ");
    bench.read = 0;
    for run in 1..=2 {
        bench.expect(&["liaison started", &format!("run {run};")]);
        bench.expect(&["liaison exited", "restart in"]);
    }
    bench.expect(&["liaison started", "run 3;"]);
    bench.expect(&[
        "liaison exited",
        "not started again: replaced by shc-serial, its fallback",
    ]);
    let fell = bench.expect(&["liaison does not hold: 3 runs in a row shorter than 1000 ms"]);
    assert_eq!(
        fell.text,
        "liaison does not hold: 3 runs in a row shorter than 1000 ms; its fallback: liaison, shc stopped for good, then shc-serial started once every one is reaped"
    );
    assert_eq!(fell.priority, ERR, "{fell:?}");
    assert_eq!(
        bench.count(&["shc-serial started: pid"]),
        0,
        "the reserve started before the fallback:\n{}",
        bench.said()
    );
    bench.expect(&[
        "shc replaced by liaison's fallback",
        &format!("SIGTERM to pid {shc}"),
    ]);
    // Its 500 ms of linger are the wall clock's, the test's standing still until it is reaped:
    // status 0, it exited by itself, its death written, not killed at the grace.
    bench.expect(&["shc stopped: exit status: 0", "replaced, not started again"]);
    bench.expect(&["liaison's fallback: liaison, shc dead and reaped; starting shc-serial"]);
    bench.expect(&["shc-serial started", "run 1;"]);
    let (died, started) = (marks(&death), marks(&start));
    assert_eq!((died.len(), started.len()), (1, 1), "{died:?} {started:?}");
    assert!(
        started[0] > died[0],
        "the replacement started {} ns before the replaced died",
        died[0] - started[0]
    );
    assert!(!alive(shc));
    // Five backoffs of the cap and more: nothing replaced comes back, the replacement runs once.
    bench.listen(Duration::from_secs(2));
    for (name, runs) in [
        ("liaison", 3),
        ("shc", 1),
        ("shc-serial", 1),
        ("collector", 1),
    ] {
        assert_eq!(
            bench.count(&[&format!("{name} started: pid")]),
            runs,
            "{name}:\n{}",
            bench.said()
        );
    }
    for word in [
        "collector exited",
        "collector frozen",
        "collector stopped",
        "collector replaced by",
    ] {
        assert_eq!(bench.count(&[word]), 0, "{word}:\n{}", bench.said());
    }
    assert!(alive(collector));
    bench.terminate();
    bench.expect(&["stopped: every process stopped"]);
    assert!(bench.ran());
}

/// Case 13: the fallback is set off by the mark and by nothing before it. A process whose every
/// run holds `stable_ms` dies again and again, and never falls back; one that dies
/// `unstable_after` − 1 times, then holds `stable_ms`, does not either — and once it held, it takes
/// `unstable_after` new short runs, not one, to fall back. The reserves stay unstarted until then,
/// and the supervisor's stop ends them too. On the test's clock: the short runs short and the
/// held ones held on every machine, and three deaths of the one that holds waited for, not
/// counted in a duration.
#[test]
fn a_death_alone_or_a_run_that_holds_does_not_set_off_the_fallback() {
    let dir = Bench::dir("no-fallback");
    let (held, die, steady_dies) = (dir.join("held"), dir.join("die"), dir.join("steady-dies"));
    let (held_arg, die_arg, steady_dies_arg) = (
        held.display().to_string(),
        die.display().to_string(),
        steady_dies.display().to_string(),
    );
    let mut bench = Bench::turned(
        "no-fallback",
        r#""restart_first_ms": 500, "restart_max_ms": 1000, "stable_ms": 1000, "unstable_after": 3,"#,
        &[
            falling_back(
                child(
                    "liaison",
                    &[
                        "--quiet",
                        "--exit-after-ms",
                        "30",
                        "--unless",
                        &held_arg,
                        "--exit-if",
                        &die_arg,
                    ],
                    None,
                ),
                r#"{"start": ["spare"]}"#,
            ),
            child("spare", &["--quiet"], None),
            falling_back(
                // It lives until the test makes it exit, 1.2 s of the clock after each start.
                child("steady", &["--quiet", "--exit-if", &steady_dies_arg], None),
                r#"{"start": ["spare2"]}"#,
            ),
            child("spare2", &["--quiet"], None),
        ],
        &["liaison"],
        &Refusing::default(),
    );
    bench.expect(&["liaison exited", "restart in 500 ms"]);
    bench.expect(&["liaison exited", "restart in 1000 ms"]);
    // Two short runs: the third start, a second of the clock from now, finds it let live — the
    // clock moves only once the file is written.
    std::fs::write(&held, b"").unwrap();
    bench.young("liaison", false);
    let lives = bench.expect(&["liaison started", "run 3;"]).at;
    // Its run holds `stable_ms` (1 s) before it is made to die.
    bench.listen(Duration::from_millis(1_500));
    assert!(bench.now() - lives >= Duration::from_millis(1_000));
    assert_eq!(bench.count(&["does not hold"]), 0, "{}", bench.said());
    // It held: its count is back at zero, and three short runs are needed again. It dies by
    // itself from now: the clock waits for each death.
    bench.young("liaison", true);
    std::fs::write(&die, b"").unwrap();
    bench.expect(&["liaison exited", "restart in 500 ms"]);
    bench.expect(&["liaison exited", "restart in 1000 ms"]);
    assert_eq!(
        bench.count(&["liaison does not hold"]),
        0,
        "{}",
        bench.said()
    );
    assert_eq!(bench.count(&["spare started: pid"]), 0, "{}", bench.said());
    bench.expect(&["liaison exited", "not started again: replaced by spare"]);
    bench.expect(&["liaison does not hold: 3 runs", "then spare started"]);
    bench.expect(&["spare started", "run 1;"]);
    assert_eq!(bench.count(&["liaison exited"]), 5, "{}", bench.said());
    // steady dies at each of its runs, each one held: three deaths waited for, each followed by
    // the first delay (its count back at zero), never marked, its reserve never started.
    bench.read = 0;
    let mut start = bench.expect(&["steady started", "run 1;"]).at;
    for run in 2..=4 {
        bench.until(start + Duration::from_millis(1_200));
        let exited = bench.exit_by(&steady_dies, "steady");
        assert!(
            exited.text.contains("restart in 500 ms")
                && number_after(&exited.text, "after ") >= 1_200,
            "{}",
            exited.text
        );
        start = bench.expect(&["steady started", &format!("run {run};")]).at;
    }
    assert_eq!(bench.count(&["steady exited"]), 3, "{}", bench.said());
    for word in [
        "steady does not hold",
        "spare2 started: pid",
        "steady's fallback",
    ] {
        assert_eq!(bench.count(&[word]), 0, "{word}:\n{}", bench.said());
    }
    bench.terminate();
    bench.expect(&["stopped: every process stopped"]);
    assert!(bench.ran());
    assert_eq!(bench.count(&["spare2 started: pid"]), 0, "{}", bench.said());
}

/// Case 14: the replacement is supervised as any process: dead, it is started again with the
/// backoff; marked when it does not hold, and started again all the same — never given up. On the
/// test's clock: every run of 30 ms short on every machine.
#[test]
fn the_replacement_is_supervised_like_the_others() {
    let mut bench = Bench::turned(
        "replacement",
        r#""restart_first_ms": 100, "restart_max_ms": 300, "stable_ms": 1000, "unstable_after": 2,"#,
        &[
            falling_back(
                child("a", &["--quiet", "--exit-after-ms", "30"], None),
                r#"{"start": ["b"]}"#,
            ),
            child("b", &["--quiet", "--exit-after-ms", "30"], None),
        ],
        &["a", "b"],
        &Refusing::default(),
    );
    bench.expect(&[
        "a does not hold: 2 runs",
        "its fallback: a stopped for good, then b started",
    ]);
    bench.expect(&["a's fallback: a dead and reaped; starting b"]);
    bench.expect(&["b started", "run 1;"]);
    bench.expect(&["b exited", "restart in 100 ms"]);
    bench.expect(&["b started", "run 2;"]);
    bench.expect(&["b exited", "restart in 200 ms"]);
    let marked = bench.expect(&[
        "b does not hold: 2 runs in a row shorter than 1000 ms; started again every 300 ms at most",
    ]);
    assert_eq!(marked.priority, ERR);
    for run in 3..=6 {
        bench.expect(&["b started", &format!("run {run};")]);
    }
    assert_eq!(bench.count(&["a started: pid"]), 2, "{}", bench.said());
    assert_eq!(bench.count(&["b does not hold"]), 1, "{}", bench.said());
    bench.terminate();
    bench.expect(&["stopped: every process stopped"]);
    assert!(bench.ran());
}

/// The life of the processes of cases 16 to 18, which outlive their signals refused: each ends by
/// itself, so that a failed assertion leaves none behind holding the test's output.
const LEFT: &str = "30000";

/// Case 16: a signal the kernel refuses is said, the process is not taken for stopped, and the
/// signal is sent again at a bounded pace until it is taken. A frozen process that ignores SIGTERM,
/// its signals refused: the SIGTERM refused (`err`, its name, the signal, the error), the SIGKILL
/// at the grace refused too, one line each; then sent again once a second, counted, never
/// journaled again, while it lives on — not started again. Its signals taken: the SIGKILL goes, it
/// is reaped and restarted. On the test's clock: the grace and the pace, to the turn.
#[test]
fn a_refused_signal_is_said_and_sent_again_until_it_is_taken() {
    let signals = Refusing::default();
    signals.refuse(true);
    let mut bench = Bench::turned(
        "refused",
        r#""stop_grace_ms": 500, "restart_first_ms": 100, "report_ms": 500,"#,
        &[child(
            "numb",
            &["--ignore-term", "--beats", "3", "--exit-after-ms", LEFT],
            Some(100),
        )],
        &[],
        &signals,
    );
    bench.deaf("numb");
    let numb = number_after(&bench.expect(&["numb started", "run 1;"]).text, "pid ");
    let frozen = bench.expect(&["numb frozen", &format!("SIGTERM to pid {numb}")]);
    let term = bench.expect(&[&format!("numb: SIGTERM to pid {numb} refused")]);
    assert_eq!(term.priority, ERR, "{term:?}");
    assert!(
        term.text.contains("Operation not permitted")
            && term.text.contains("not taken for stopped"),
        "{}",
        term.text
    );
    let alive_at_grace = bench.expect(&[
        "numb alive 500 ms after its SIGTERM, refused 1 times",
        &format!("SIGKILL to pid {numb}"),
    ]);
    assert_eq!(alive_at_grace.at - frozen.at, Duration::from_millis(500));
    let kill = bench.expect(&[&format!("numb: SIGKILL to pid {numb} refused")]);
    assert_eq!(kill.priority, ERR, "{kill:?}");
    assert!(
        kill.text.contains("Operation not permitted"),
        "{}",
        kill.text
    );
    // Sent again, twice, each a second after the one before, to the turn: the instants of the
    // turns that sent them.
    let mut sent = vec![kill.at];
    let mut sends = signals.sends();
    let deadline = Instant::now() + BOUND;
    while sent.len() < 3 {
        assert!(
            Instant::now() < deadline,
            "{} sends again within {BOUND:?}: the SIGKILL is not sent again",
            sent.len() - 1
        );
        bench.pull();
        if signals.sends() > sends {
            assert_eq!(signals.sends(), sends + 1, "two sends in one turn");
            sends = signals.sends();
            sent.push(bench.now());
        }
    }
    for pair in sent.windows(2) {
        assert_eq!(pair[1] - pair[0], Duration::from_secs(1), "{sent:?}");
    }
    assert!(alive(numb), "taken for dead");
    assert_eq!(bench.count(&["numb started: pid"]), 1, "{}", bench.said());
    assert_eq!(bench.count(&["refused:"]), 2, "{}", bench.said());
    assert_eq!(bench.count(&["numb stopped"]), 0, "{}", bench.said());
    let report = bench.expect(&["counters:", "signals refused"]);
    assert!(
        number_after(&report.text, "signals refused ") >= 2,
        "{}",
        report.text
    );

    signals.refuse(false);
    let taken = bench.expect(&[&format!("numb: SIGKILL to pid {numb} taken, after")]);
    assert!(number_after(&taken.text, "after ") >= 3, "{}", taken.text);
    bench.expect(&["numb stopped: signal: 9"]);
    bench.expect(&["numb started", "run 2;"]);
    assert!(!alive(numb));
    bench.terminate();
    bench.expect(&["stopped: every process stopped"]);
    assert!(bench.ran());
}

/// Case 17: never two runs of one process, nor a replacement before what it replaces is reaped,
/// when a signal is refused. The fallback goes off, the process it stops lives on, its SIGTERM and
/// SIGKILL refused: for 2 s it is not started again, the replacement not started. Its signals
/// taken: it is killed, reaped, and only then is the replacement started. On the test's clock:
/// the short runs that set the fallback off short on every machine.
#[test]
fn a_process_that_cannot_be_killed_is_neither_started_again_nor_replaced() {
    let signals = Refusing::default();
    signals.refuse(true);
    let mut bench = Bench::turned(
        "unkillable",
        r#""stop_grace_ms": 300, "restart_first_ms": 100, "restart_max_ms": 400, "stable_ms": 1000, "unstable_after": 3,"#,
        &[
            falling_back(
                child("liaison", &["--quiet", "--exit-after-ms", "30"], None),
                r#"{"stop": ["shc"], "start": ["shc-serial"]}"#,
            ),
            child("shc", &["--quiet", "--exit-after-ms", LEFT], None),
            child("shc-serial", &["--quiet", "--exit-after-ms", LEFT], None),
        ],
        &["liaison"],
        &signals,
    );
    let shc = number_after(&bench.expect(&["shc started", "run 1;"]).text, "pid ");
    bench.read = 0;
    bench.expect(&["liaison does not hold", "its fallback"]);
    bench.expect(&[
        "shc replaced by liaison's fallback",
        &format!("SIGTERM to pid {shc}"),
    ]);
    let term = bench.expect(&[&format!("shc: SIGTERM to pid {shc} refused")]);
    assert_eq!(term.priority, ERR, "{term:?}");
    let kill = bench.expect(&[&format!("shc: SIGKILL to pid {shc} refused")]);
    assert_eq!(kill.priority, ERR, "{kill:?}");
    bench.listen(Duration::from_secs(2));
    assert!(alive(shc));
    for (words, n) in [
        (&["shc started: pid"][..], 1),
        (&["shc-serial started: pid"][..], 0),
        (&["dead and reaped"][..], 0),
        (&["shc stopped:"][..], 0),
    ] {
        assert_eq!(bench.count(words), n, "{words:?}:\n{}", bench.said());
    }

    signals.refuse(false);
    bench.expect(&[&format!("shc: SIGKILL to pid {shc} taken")]);
    bench.expect(&["shc stopped: signal: 9", "replaced, not started again"]);
    bench.expect(&["liaison's fallback: liaison, shc dead and reaped; starting shc-serial"]);
    bench.expect(&["shc-serial started", "run 1;"]);
    assert!(!alive(shc));
    assert_eq!(bench.count(&["shc started: pid"]), 1, "{}", bench.said());
    bench.terminate();
    bench.expect(&["stopped: every process stopped"]);
    assert!(bench.ran());
}

/// Case 18: the supervisor's stop ends, in a bounded time, when a process cannot be killed: at
/// `stop_grace_ms` and 3 s after its SIGTERM, the survivor named (`err`), its pid, the signal
/// refused; the watchdog left armed, never disarmed (no `V`), fed until then; `run` returns false.
#[test]
fn the_stop_ends_with_a_survivor_said_and_the_watchdog_armed() {
    let signals = Refusing::default();
    signals.refuse(true);
    let grace = 300;
    let mut bench = Bench::library(
        "survivor",
        &format!(
            r#"{} "stop_grace_ms": {grace},"#,
            watchdog_config("survivor")
        ),
        &[
            child("deaf", &["--quiet", "--exit-after-ms", LEFT], None),
            child("q", &["--quiet", "--exit-after-ms", LEFT], None),
        ],
        &["watchdog"],
        &signals,
    );
    let deaf = number_after(&bench.expect(&["deaf started"]).text, "pid ");
    bench.read = 0;
    bench.expect(&["q started"]);
    bench.fed();
    // Every signal refused: both survive.
    let asked = Instant::now();
    bench.terminate();
    bench.read = 0;
    let term = bench.expect(&[&format!("deaf: SIGTERM to pid {deaf} refused")]);
    assert_eq!(term.priority, ERR, "{term:?}");
    let kill = bench.expect(&[&format!("deaf: SIGKILL to pid {deaf} refused")]);
    assert_eq!(kill.priority, ERR, "{kill:?}");
    let survived = bench.expect(&[&format!("deaf survived the stop: pid {deaf}")]);
    assert_eq!(survived.priority, ERR, "{survived:?}");
    assert!(
        survived.text.contains("SIGKILL refused"),
        "{}",
        survived.text
    );
    let stopped =
        bench.expect(&["stopped, 2 not: deaf, q alive 3300 ms after the SIGTERM received"]);
    assert_eq!(stopped.priority, ERR, "{stopped:?}");
    let armed = bench.expect(&["watchdog left armed", "a process survived the stop"]);
    assert_eq!(armed.priority, ERR, "{armed:?}");
    assert!(!bench.ran(), "a survivor is not a clean stop");
    // Not before its grace and 3 s, from an instant before the stop was asked for; how much later
    // is the machine's.
    let took = asked.elapsed();
    assert!(
        took >= Duration::from_millis(3_300),
        "the stop took {took:?}"
    );
    assert_eq!(
        bench.count(&["every process stopped"]),
        0,
        "{}",
        bench.said()
    );
    let written = bench.watchdog();
    assert!(
        !written.is_empty() && written.iter().all(|b| *b == b'.'),
        "a V with a survivor: {written:?}"
    );
    assert!(alive(deaf), "it survived");
    // The test's own: its children, the supervisor's being a thread of it.
    for line in bench.lines.clone() {
        if line.text.contains("survived the stop: pid ") {
            let pid = number_after(&line.text, "pid ");
            let pid = Pid::from_raw(i32::try_from(pid).unwrap()).unwrap();
            let _ = kill_process(pid, Signal::KILL);
        }
    }
}

/// Case 19: the statuses of the binary's own exits do not depend on its standard error: closed —
/// a pipe without its reader, as the image's FIFO once `logger` is dead —, its usage refused, its
/// configuration refused (status 2, contract § 2), its socket that cannot be bound and its
/// watchdog that cannot be armed (status 1, § 10) are the same as with it open. A panic's 101 is
/// never one of them.
#[test]
fn the_exit_status_holds_when_standard_error_is_closed() {
    let dir = Bench::dir("stderr");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, text: String| {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path.display().to_string()
    };
    let refused = write(
        "refused.json",
        r#"{"socket": "/x", "unknown": 1, "processes": []}"#.to_string(),
    );
    let unbound = write(
        "unbound.json",
        format!(
            r#"{{"socket": {:?}, "journal": {:?}, "processes": [{}]}}"#,
            dir.join("absent/supervisor.sock"),
            dir.join("log"),
            child("q", &["--quiet"], None)
        ),
    );
    let unarmed = write(
        "unarmed.json",
        format!(
            r#"{{"socket": {:?}, "journal": {:?}, "watchdog": {{"device": {:?}, "timeout_s": 2}}, "processes": [{}]}}"#,
            dir.join("supervisor.sock"),
            dir.join("log"),
            dir.join("absent-watchdog"),
            child("q", &["--quiet"], None)
        ),
    );
    for (args, status) in [
        (vec![], 2),
        (vec!["a".to_string(), "b".to_string()], 2),
        (vec![refused], 2),
        (vec![unbound], 1),
        (vec![unarmed], 1),
    ] {
        for closed in [false, true] {
            let mut command = Command::new(SUPERVISOR);
            command.args(&args).stdout(Stdio::null());
            if closed {
                let (reader, writer) = io::pipe().unwrap();
                drop(reader);
                command.stderr(writer);
            } else {
                command.stderr(Stdio::null());
            }
            let got = command.status().unwrap();
            assert_eq!(
                got.code(),
                Some(status),
                "{args:?}, standard error closed: {closed}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
