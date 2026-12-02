// The hand controller's journal: its `shc: …` lines, on its standard output and errors, written so
// that the program never dies of them and never waits for them.
//
// On the images both streams go to BusyBox's `logger` (the `ost` image's /usr/lib/cyclops/run: a
// FIFO; the `shc` image's shc-run: a pipe). A `logger` gone made the next printf kill the program
// (SIGPIPE: setup() again, the EEPROM not committed lost); a `logger` that lags filled the pipe,
// and the next printf held the main loop, and with it the relay of the keys.
//
// So a line is never written by its caller. out() and err() format it and put it in a queue,
// bounded in bytes (MAX_PENDING_BYTES), and return; one thread of the journal's own writes the
// lines, in their order, each to its stream, with write(2). A line the queue cannot take (full: the
// reader lags) or the stream refuses (EPIPE: the reader is gone; SIGPIPE is ignored from start())
// is lost and counted; the next line a stream takes is preceded by `shc: journal: <n> lines lost`,
// the count since the last line written. The lines keep their text.
//
// --print-config's output is not the journal: it is the command's answer, on stdout, and the
// program ends after it.
#pragma once

#include <cstddef>

namespace journal
{

/// The bytes of lines that may wait for the writer: a pipe's default capacity on Linux. One line
/// longer than that passes when nothing else waits.
constexpr std::size_t MAX_PENDING_BYTES = 64 * 1024;

/// How long the program waits for its last lines before it exits or executes itself again.
constexpr int EXIT_FLUSH_MS = 200;

/// Ignores SIGPIPE and starts the writer; first thing in main(). Without a writer (the thread
/// refused), every line is lost, counted.
void start();

/// A line, without its '\n', for the standard output; never waits.
void out(const char *format, ...) __attribute__((format(printf, 1, 2)));

/// A line, without its '\n', for the standard error; never waits.
void err(const char *format, ...) __attribute__((format(printf, 1, 2)));

/// Waits until every line queued has been written or lost, `ms` at most: true if so.
bool flush(int ms);

/// The lines lost since the last line written.
unsigned long lost();

} // namespace journal
