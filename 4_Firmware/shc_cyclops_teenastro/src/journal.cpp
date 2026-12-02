// The hand controller's journal (journal.h): the queue, its writer thread, the count of the lines
// lost.

#include "journal.h"

#include <cerrno>
#include <chrono>
#include <condition_variable>
#include <csignal>
#include <cstdarg>
#include <cstdio>
#include <deque>
#include <mutex>
#include <pthread.h>
#include <string>
#include <unistd.h>

namespace journal
{
namespace
{

struct Line
{
    int fd;
    std::string text;
};

struct State
{
    std::mutex mutex;
    std::condition_variable wake; // a line queued
    std::condition_variable idle; // nothing left to write
    std::deque<Line> lines;
    std::size_t bytes = 0;
    unsigned long lost = 0;
    bool busy = false;   // the writer is writing a line
    bool writer = false; // a writer runs
};

/// Never destroyed: the writer thread waits on its condition variables until the process ends, and
/// destroying one it waits on at exit() blocks (glibc's pthread_cond_destroy waits for its waiters).
State &state()
{
    static State *const s = new State;
    return *s;
}

/// write(2) of the whole of `text`, again after a signal or a part; false if the stream refuses it.
bool writeAll(int fd, const std::string &text)
{
    std::size_t done = 0;
    while (done < text.size())
    {
        const ssize_t n = ::write(fd, text.data() + done, text.size() - done);
        if (n < 0 && errno == EINTR)
            continue;
        if (n <= 0)
            return false;
        done += static_cast<std::size_t>(n);
    }
    return true;
}

void *writeLines(void *)
{
    std::unique_lock<std::mutex> lock(state().mutex);
    for (;;)
    {
        state().busy = false;
        while (state().lines.empty())
        {
            state().idle.notify_all();
            state().wake.wait(lock);
        }
        Line line = std::move(state().lines.front());
        state().lines.pop_front();
        state().bytes -= line.text.size();
        const unsigned long lost = state().lost;
        state().lost = 0;
        state().busy = true;
        lock.unlock();

        std::string text;
        if (lost > 0)
            text = "shc: journal: " + std::to_string(lost) + (lost == 1 ? " line lost\n" : " lines lost\n");
        text += line.text;
        text += '\n';
        const bool written = writeAll(line.fd, text);

        lock.lock();
        if (!written)
            state().lost += lost + 1;
    }
    return nullptr;
}

void queue(int fd, const char *format, std::va_list args)
{
    std::va_list again;
    va_copy(again, args);
    char small[256];
    const int n = std::vsnprintf(small, sizeof small, format, args);
    std::string text;
    if (n >= 0 && static_cast<std::size_t>(n) < sizeof small)
        text.assign(small, static_cast<std::size_t>(n));
    else if (n >= 0)
    {
        text.resize(static_cast<std::size_t>(n));
        std::vsnprintf(&text[0], text.size() + 1, format, again);
    }
    va_end(again);

    {
        std::lock_guard<std::mutex> lock(state().mutex);
        const bool fits = state().lines.empty() || state().bytes + text.size() <= MAX_PENDING_BYTES;
        if (!state().writer || !fits)
        {
            ++state().lost;
            return;
        }
        state().bytes += text.size();
        state().lines.push_back(Line{fd, std::move(text)});
    }
    state().wake.notify_one();
}

} // namespace

void start()
{
    // A stream whose reader is gone answers EPIPE to the writer, instead of killing the program.
    std::signal(SIGPIPE, SIG_IGN);
    std::lock_guard<std::mutex> lock(state().mutex);
    if (state().writer)
        return;
    pthread_t thread;
    if (pthread_create(&thread, nullptr, writeLines, nullptr) == 0)
    {
        pthread_detach(thread);
        state().writer = true;
    }
}

void out(const char *format, ...)
{
    std::va_list args;
    va_start(args, format);
    queue(STDOUT_FILENO, format, args);
    va_end(args);
}

void err(const char *format, ...)
{
    std::va_list args;
    va_start(args, format);
    queue(STDERR_FILENO, format, args);
    va_end(args);
}

bool flush(int ms)
{
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(ms);
    std::unique_lock<std::mutex> lock(state().mutex);
    return state().idle.wait_until(lock, deadline, [] { return !state().writer || (!state().busy && state().lines.empty()); });
}

unsigned long lost()
{
    std::lock_guard<std::mutex> lock(state().mutex);
    return state().lost;
}

} // namespace journal
