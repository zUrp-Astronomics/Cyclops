//! The **journal** of a process: its lines for the human, on its standard error, written so that
//! the process never dies of it and never waits for it.
//!
//! The journal is an annex. On the images, a process's standard error is a FIFO or a pipe read by
//! BusyBox's `logger` (`4_Firmware/image/README.md`); on another system, whatever its starter gave.
//! Writing there directly from a loop, as std's printing macros do, ties the loop to the reader: a
//! reader gone makes the next write fail with `EPIPE`, and the macro panics; a reader that lags
//! fills the pipe, and the next write blocks the loop.
//!
//! So a line is never written by the caller. [`Journal::line`] puts it in a queue, bounded in
//! bytes ([`MAX_PENDING_BYTES`]), and returns: it only takes the queue's lock, which the writer
//! holds to pop a line and never while it writes. One thread of the journal's own writes the
//! lines, in their order, each with its `\n`. A line the queue cannot take (full: the reader lags)
//! or the stream refuses (the reader is gone) is **lost and counted**; the next line the stream
//! takes is preceded by a line of its own, `<name>: journal: <n> lines lost`, the count since the
//! last line written. The lines themselves keep their text.
//!
//! A dead journal stays dead: its lines are counted and nobody reads the count. What a process
//! publishes does not depend on its journal — the liaison's events go on its socket, and the
//! record is the collector's (`7_Docs/contrat-enregistrement.md`); the journal is a copy for the
//! human.
//!
//! A process starts its journal once, in its binary ([`start`]); [`line`] writes to it from
//! anywhere. Before [`start`] — a library driven by a test in its own process — a line goes
//! nowhere. Before it exits, a binary gives its last lines a bounded time to leave ([`flush`]).
//!
//! This file is the liaison's, and the collector compiles the same one as its own module
//! (`#[path]` in `collector/src/lib.rs`): one source for both journals, and no crate between them
//! — the collector does not depend on the liaison, nor does either put its journal in
//! `cyclops-messages`, the crate of what the processes say to each other, not to the human.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// The bytes of lines that may wait for the writer: those of a pipe's default capacity on Linux.
/// One line longer than that is taken when nothing else waits.
pub const MAX_PENDING_BYTES: usize = 64 * 1024;

/// How long a binary waits for its last lines before it exits ([`flush`]).
pub const EXIT_FLUSH: Duration = Duration::from_millis(200);

struct Queue {
    lines: VecDeque<String>,
    bytes: usize,
    /// Lines lost since the last line written.
    lost: u64,
    /// The writer is writing a line.
    busy: bool,
    /// A writer runs: false if its thread could not be started, or once the journal is dropped.
    writer: bool,
}

struct Shared {
    queue: Mutex<Queue>,
    /// A line queued, or the journal dropped.
    wake: Condvar,
    /// Nothing left to write.
    idle: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        // Nothing panics while holding the lock; if it did, the queue is still a queue.
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A journal: the queue and the thread that writes it to a stream.
pub struct Journal {
    shared: Arc<Shared>,
    max_bytes: usize,
}

impl Journal {
    /// A journal on `sink`, its loss line prefixed with `name`, at most `max_bytes` waiting.
    pub fn new(name: &str, sink: impl Write + Send + 'static, max_bytes: usize) -> Journal {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue {
                lines: VecDeque::new(),
                bytes: 0,
                lost: 0,
                busy: false,
                writer: true,
            }),
            wake: Condvar::new(),
            idle: Condvar::new(),
        });
        let writer = Arc::clone(&shared);
        let name = name.to_string();
        let started = thread::Builder::new()
            .name("journal".into())
            .spawn(move || write_lines(&writer, &name, sink));
        if started.is_err() {
            // No writer: every line is lost, counted; the process goes on.
            shared.lock().writer = false;
        }
        Journal { shared, max_bytes }
    }

    /// Queues `text`, a line without its `\n`, or counts it lost. Never waits for the stream.
    pub fn line(&self, text: impl Into<String>) {
        let text = text.into();
        let mut queue = self.shared.lock();
        let fits =
            queue.lines.is_empty() || queue.bytes.saturating_add(text.len()) <= self.max_bytes;
        if !queue.writer || !fits {
            queue.lost = queue.lost.saturating_add(1);
            return;
        }
        queue.bytes = queue.bytes.saturating_add(text.len());
        queue.lines.push_back(text);
        drop(queue);
        self.shared.wake.notify_one();
    }

    /// Waits until every line queued has been written or lost, `within` at most. True if so.
    pub fn flush(&self, within: Duration) -> bool {
        let start = Instant::now();
        let mut queue = self.shared.lock();
        while queue.writer && (queue.busy || !queue.lines.is_empty()) {
            let left = within.saturating_sub(start.elapsed());
            if left.is_zero() {
                return false;
            }
            queue = self
                .shared
                .idle
                .wait_timeout(queue, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
    }

    /// The lines lost since the last line written.
    pub fn lost(&self) -> u64 {
        self.shared.lock().lost
    }
}

impl Drop for Journal {
    /// The writer ends once it has written what is queued (a writer blocked on its stream stays
    /// so until the stream takes its line).
    fn drop(&mut self) {
        self.shared.lock().writer = false;
        self.shared.wake.notify_all();
    }
}

/// The writer's thread: pops each line, writes it after the count of the lines lost before it.
fn write_lines(shared: &Shared, name: &str, mut sink: impl Write) {
    loop {
        let (line, lost) = {
            let mut queue = shared.lock();
            queue.busy = false;
            while queue.lines.is_empty() {
                shared.idle.notify_all();
                if !queue.writer {
                    return;
                }
                queue = shared
                    .wake
                    .wait(queue)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            let Some(line) = queue.lines.pop_front() else {
                continue;
            };
            queue.bytes = queue.bytes.saturating_sub(line.len());
            queue.busy = true;
            (line, std::mem::take(&mut queue.lost))
        };
        let mut text = String::with_capacity(line.len().saturating_add(64));
        if lost > 0 {
            text.push_str(&loss_line(name, lost));
            text.push('\n');
        }
        text.push_str(&line);
        text.push('\n');
        if sink
            .write_all(text.as_bytes())
            .and_then(|()| sink.flush())
            .is_err()
        {
            let mut queue = shared.lock();
            queue.lost = queue.lost.saturating_add(lost).saturating_add(1);
        }
    }
}

/// The line that says how many lines were lost since the last one written.
pub fn loss_line(name: &str, lost: u64) -> String {
    let lines = if lost == 1 { "line" } else { "lines" };
    format!("{name}: journal: {lost} {lines} lost")
}

static JOURNAL: OnceLock<Journal> = OnceLock::new();

/// Starts the process's journal on its standard error, `name` the prefix of its loss line. Once:
/// a second call keeps the first journal.
pub fn start(name: &str) {
    let _ = JOURNAL.get_or_init(|| Journal::new(name, io::stderr(), MAX_PENDING_BYTES));
}

/// Writes `text` to the process's journal, without waiting; nowhere before [`start`].
pub fn line(text: impl Into<String>) {
    if let Some(journal) = JOURNAL.get() {
        journal.line(text);
    }
}

/// Gives the process's journal `within` at most to write what is queued; for the exit paths.
pub fn flush(within: Duration) -> bool {
    JOURNAL.get().is_none_or(|journal| journal.flush(within))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// A stream that keeps what it is given.
    #[derive(Clone, Default)]
    struct Kept(Arc<Mutex<Vec<u8>>>);

    impl Kept {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    impl Write for Kept {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A stream whose reader is gone.
    struct Dead;

    impl Write for Dead {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A stream whose reader reads nothing until it is opened: its first write says it is held,
    /// and waits for the gate.
    struct Held {
        kept: Kept,
        entered: Option<mpsc::Sender<()>>,
        gate: mpsc::Receiver<()>,
    }

    impl Write for Held {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if let Some(entered) = self.entered.take() {
                entered.send(()).unwrap();
                self.gate.recv().unwrap();
            }
            self.kept.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn lines_are_written_in_their_order_each_with_its_newline() {
        let kept = Kept::default();
        let journal = Journal::new("t", kept.clone(), MAX_PENDING_BYTES);
        journal.line("one");
        journal.line(String::from("two"));
        assert!(journal.flush(Duration::from_secs(5)));
        assert_eq!(kept.text(), "one\ntwo\n");
        assert_eq!(journal.lost(), 0);
    }

    #[test]
    fn a_dead_stream_loses_and_counts_every_line_and_never_panics() {
        let journal = Journal::new("t", Dead, MAX_PENDING_BYTES);
        for n in 0..100 {
            journal.line(format!("line {n}"));
        }
        assert!(journal.flush(Duration::from_secs(5)));
        assert_eq!(journal.lost(), 100);
    }

    /// The stream held on the first line: the queue takes `max_bytes`, the lines past it are lost
    /// without waiting; once the stream takes again, the first line written after the loss is the
    /// count of the lines lost, then the lines kept, in their order.
    #[test]
    fn a_held_stream_never_holds_the_caller_and_the_next_line_written_says_the_loss() {
        let kept = Kept::default();
        let (entered, held) = mpsc::channel();
        let (open, gate) = mpsc::channel();
        let journal = Journal::new(
            "t",
            Held {
                kept: kept.clone(),
                entered: Some(entered),
                gate,
            },
            10,
        );
        journal.line("a");
        held.recv_timeout(Duration::from_secs(5)).unwrap();
        // The lines, from another thread: a `line()` that waited for the stream would wait for the
        // gate, which only this thread opens, for ever. Ten seconds without them is that wait, not a
        // slow machine (they take microseconds); the gate is then opened, so that the test ends.
        let (done, lined) = mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(|| {
                for text in ["bbbbb", "ccccc", "ddddd", "eeeee", "fffff"] {
                    journal.line(text);
                }
                let _ = done.send(());
            });
            let waited = lined.recv_timeout(Duration::from_secs(10)).is_err();
            if waited {
                open.send(()).unwrap();
            }
            assert!(!waited, "line() waited");
        });
        assert_eq!(journal.lost(), 3);
        assert!(
            !journal.flush(Duration::from_millis(50)),
            "the stream is held"
        );
        open.send(()).unwrap();
        assert!(journal.flush(Duration::from_secs(5)));
        journal.line("g");
        assert!(journal.flush(Duration::from_secs(5)));
        assert_eq!(
            kept.text(),
            "a\nt: journal: 3 lines lost\nbbbbb\nccccc\ng\n"
        );
        assert_eq!(journal.lost(), 0);
    }

    #[test]
    fn one_line_longer_than_the_bound_passes_when_nothing_waits() {
        let kept = Kept::default();
        let journal = Journal::new("t", kept.clone(), 4);
        journal.line("0123456789");
        assert!(journal.flush(Duration::from_secs(5)));
        assert_eq!(kept.text(), "0123456789\n");
    }

    #[test]
    fn the_loss_line_says_one_line_or_lines() {
        assert_eq!(loss_line("x", 1), "x: journal: 1 line lost");
        assert_eq!(loss_line("x", 7), "x: journal: 7 lines lost");
    }
}
