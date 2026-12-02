// SOURCE: cyclops — 4_Firmware/liaison/src/real_time.rs, the unit tests' bound in real time
// AUTHOR: engineer
// DATE: 2026-10-18 (#213; the tool's most constraining delay: 2026-10-19, #252)
// STATUS: active
//
// B3 applied to the suite (`4_Firmware/mutants/CARTE.md`, « How to read a row »: a timeout is not a
// detection [arbitrage de l'architecte, 2026-10-18]): a unit test that drives the liaison's code —
// its loop, the relay's accept, a read of the line — runs under a bound in **real time**, so that
// code which no longer returns fails its test by name instead of hanging the suite until a time
// limit kills it, unnamed. Real time, not the line's: a mutant that stops the virtual clock stops
// any bound counted on it. The bound acts outside the call that blocks — the test runs on a thread
// of its own, and the test's thread waits for it at most `BOUND` — because some of those calls
// never come back to the test's code (the relay's accept loop calls nothing of the test's).
//
// Ten seconds: the longest unit test it holds takes about 0.1 s on the pod's machine, and the bound
// must stay well under the delay the mutation tool gives a mutant's whole test command, the test
// binaries played before this one included. That delay is set per pass, from the baseline: 45 s for
// the liaison in run 2036, 20 to 44 s per shard in run 2199 — the most constraining, 20 s, is the
// one ten seconds must stay under. A thread that hangs is left behind, spinning; it ends with the
// test binary.
//
// The integration tests have their own (`tests/common/mod.rs`, `Watchdog`): they do not see this
// module, compiled only with the crate's unit tests.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// The real-time bound of a unit test.
pub(crate) const BOUND: Duration = Duration::from_secs(10);

/// Runs `check` on a thread of its own and waits for it at most [`BOUND`] of real time: past it,
/// the calling test fails, named. A panic of `check` is the test's.
pub(crate) fn bounded(check: impl FnOnce() + Send + 'static) {
    let test = std::thread::current()
        .name()
        .unwrap_or("a unit test")
        .to_string();
    let (done, finished) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        check();
        let _ = done.send(());
    });
    match finished.recv_timeout(BOUND) {
        Ok(()) => thread.join().unwrap(),
        Err(RecvTimeoutError::Timeout) => {
            panic!(
                "{test}: not ended within {BOUND:?} of real time (B3): the code under test hangs"
            )
        }
        Err(RecvTimeoutError::Disconnected) => {
            if let Err(panic) = thread.join() {
                std::panic::resume_unwind(panic);
            }
        }
    }
}
