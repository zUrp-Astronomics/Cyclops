// The hand controller's journal (src/journal.*) alone, against a pipe the test holds as the images'
// `logger` can leave it: its standard error a pipe full that nobody reads (the `logger` held), then
// a pipe whose reader is gone (the `logger` dead). No rig: the journal and this process only.
//
// The held pipe: the caller never waits, the lines past the queue's bound are lost and counted,
// and once the pipe is read again the journal writes `shc: journal: <n> lines lost` before the
// next line it takes, <n> the lines missing from what it wrote. The dead pipe: each line is lost
// and counted, and the process lives (SIGPIPE at its default before journal::start(), as on the
// images).
//
// One process, the two in that order: the journal is the process's, started once.
//
//   journal_tests    exit status 1 if a check fails

#include "journal.h"

#include <atomic>
#include <cerrno>
#include <chrono>
#include <csignal>
#include <cstdio>
#include <cstring>
#include <fcntl.h>
#include <poll.h>
#include <sstream>
#include <string>
#include <thread>
#include <unistd.h>
#include <vector>

namespace
{

using std::chrono::milliseconds;
using std::chrono::steady_clock;

int g_failed = 0;
std::vector<std::string> g_failures;

void check(bool ok, const std::string &what)
{
    std::printf("%s %s\n", ok ? "ok  " : "FAIL", what.c_str());
    std::fflush(stdout);
    if (!ok)
    {
        ++g_failed;
        g_failures.push_back(what);
    }
}

/// The lines queued while the pipe is held: 200 of 1 000 bytes, three times the queue's bound.
constexpr int HELD_LINES = 200;
constexpr std::size_t LINE_BYTES = 1000;

std::string heldLine(int n)
{
    char head[32];
    std::snprintf(head, sizeof head, "line %03d ", n);
    std::string text(head);
    text.resize(LINE_BYTES, 'x');
    return text;
}

/// Fills `fd`, a pipe's write end, to its last byte; the bytes written.
std::size_t fill(int fd)
{
    const int flags = fcntl(fd, F_GETFL);
    fcntl(fd, F_SETFL, flags | O_NONBLOCK);
    const std::string chunk(4096, '.');
    std::size_t filled = 0;
    for (const std::size_t size : {chunk.size(), std::size_t(1)})
        for (ssize_t n; (n = ::write(fd, chunk.data(), size)) > 0;)
            filled += static_cast<std::size_t>(n);
    fcntl(fd, F_SETFL, flags);
    return filled;
}

/// What `fd` gives until it has given `end`, 10 s at most.
std::string readUntil(int fd, const std::string &end)
{
    std::string text;
    const auto deadline = steady_clock::now() + std::chrono::seconds(10);
    char buf[65536];
    while (text.find(end) == std::string::npos && steady_clock::now() < deadline)
    {
        struct pollfd p {};
        p.fd = fd;
        p.events = POLLIN;
        if (poll(&p, 1, 100) <= 0)
            continue;
        const ssize_t n = ::read(fd, buf, sizeof buf);
        if (n <= 0)
            break;
        text.append(buf, static_cast<std::size_t>(n));
    }
    return text;
}

std::vector<std::string> split(const std::string &text)
{
    std::vector<std::string> lines;
    std::istringstream in(text);
    for (std::string line; std::getline(in, line);)
        lines.push_back(line);
    return lines;
}

/// The `logger` held, then read again: the loss line, and the count it gives.
void held(int reader)
{
    journal::err("first");
    // The writer takes « first » and waits on the full pipe (whether it took it before the lines
    // below or after changes where the loss line falls by one line, which the checks allow).
    std::this_thread::sleep_for(milliseconds(200));
    // The lines, from another thread: lines that waited for the pipe would wait for this thread to
    // read it, for ever. Ten seconds without them is that wait, not a slow machine (they take
    // milliseconds): the pipe is then read, so that the test ends, failed.
    std::atomic<bool> queued {false};
    std::thread queuing([&]
    {
        for (int n = 0; n < HELD_LINES; ++n)
            journal::err("%s", heldLine(n).c_str());
        queued = true;
    });
    const auto start = steady_clock::now();
    while (!queued && steady_clock::now() - start < std::chrono::seconds(10))
        std::this_thread::sleep_for(milliseconds(10));
    const bool waited = !queued;
    if (waited)
        readUntil(reader, heldLine(HELD_LINES - 1));
    queuing.join();
    check(!waited, "the pipe held, " + std::to_string(HELD_LINES) + " lines queued without waiting");
    const unsigned long lost = journal::lost();
    check(lost > 0, "the pipe held, the lines past the queue's bound lost and counted (" + std::to_string(lost) + ")");
    check(!journal::flush(100), "the pipe held, the journal does not empty");

    std::string text;
    std::thread logger([&] { text = readUntil(reader, "\nlast\n"); });
    const bool emptied = journal::flush(10000);
    journal::err("last");
    const bool flushed = journal::flush(5000);
    logger.join();
    check(emptied && flushed, "read again, the journal empties");
    check(journal::lost() == 0, "read again, nothing lost since the last line written");

    const std::size_t dots = text.find_first_not_of('.');
    check(dots != std::string::npos, "the journal wrote after the pipe's bytes");
    if (dots == std::string::npos)
        return;
    std::vector<std::string> lines = split(text.substr(dots));
    // The loss line: one, right before the first line the writer took after the losses.
    int lossAt = -1;
    unsigned long said = 0;
    int lossLines = 0;
    for (std::size_t i = 0; i < lines.size(); ++i)
    {
        unsigned long n = 0;
        char word[8] = {};
        if (std::sscanf(lines[i].c_str(), "shc: journal: %lu %7s lost", &n, word) == 2)
        {
            ++lossLines;
            lossAt = static_cast<int>(i);
            said = n;
        }
    }
    check(lossLines == 1, "read again, one loss line (" + std::to_string(lossLines) + ")");
    if (lossLines != 1)
        return;
    const std::string loss = lines[static_cast<std::size_t>(lossAt)];
    check(loss == "shc: journal: " + std::to_string(said) + " lines lost", "the loss line's form: " + loss);
    check(lossAt <= 1, "the loss line before the first line taken after the losses (line " +
                           std::to_string(lossAt) + ")");
    lines.erase(lines.begin() + lossAt);

    // What is left: « first », the lines kept in their order and with their text, « last ».
    check(!lines.empty() && lines.front() == "first", "« first » written first");
    check(!lines.empty() && lines.back() == "last", "« last » written last");
    const int kept = static_cast<int>(lines.size()) - 2;
    bool inOrder = kept > 0;
    for (int n = 0; inOrder && n < kept; ++n)
        inOrder = lines[static_cast<std::size_t>(n) + 1] == heldLine(n);
    check(inOrder, "the lines kept: the first " + std::to_string(kept) + ", in their order, their text whole");
    check(said == static_cast<unsigned long>(HELD_LINES - kept),
          "the loss line counts the lines missing: " + std::to_string(said) + " said, " +
              std::to_string(HELD_LINES - kept) + " missing");
}

/// The `logger` dead: every line lost and counted, and the process goes on.
void dead(int reader)
{
    ::close(reader);
    for (int n = 0; n < 10; ++n)
        journal::err("dead %d", n);
    check(journal::flush(5000), "the reader gone, the journal empties");
    check(journal::lost() == 10, "the reader gone, every line lost and counted (" + std::to_string(journal::lost()) + ")");
    journal::err("again");
    check(journal::flush(5000) && journal::lost() == 11, "a dead journal stays dead: its lines counted");
}

} // namespace

int main()
{
    // SIGPIPE as a program finds it on the images: the journal must ignore it, not this test.
    std::signal(SIGPIPE, SIG_DFL);
    int fds[2];
    if (pipe2(fds, O_CLOEXEC) != 0)
    {
        std::printf("FAIL pipe2: %s\n", std::strerror(errno));
        return 1;
    }
    const std::size_t filled = fill(fds[1]);
    check(filled > 0, "the pipe filled (" + std::to_string(filled) + " bytes)");
    dup2(fds[1], STDERR_FILENO);
    ::close(fds[1]);
    journal::start();

    held(fds[0]);
    dead(fds[0]);

    if (g_failed > 0)
    {
        std::printf("\n%d check(s) failed:\n", g_failed);
        for (const auto &f : g_failures)
            std::printf("  - %s\n", f.c_str());
        return 1;
    }
    std::printf("journal_tests: all checks passed\n");
    return 0;
}
