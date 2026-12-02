// What the hand controller's suites stand on: the runner of a suite (CHECK, runTests), a child
// process killed with its group, an LX200 client on a TCP port, the decoding of a :GXAS# reply, a free
// port of the loopback. Each suite builds its own rig on them (shc_rig.h, liaison_tests.cpp,
// serial_tests.cpp).
#pragma once

#include <chrono>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

namespace test
{

/// Fails the running test with a message: thrown, caught by the runner.
struct Failure
{
    std::string message;
};

#define CHECK(cond, msg)                                                                                   \
    do                                                                                                     \
    {                                                                                                      \
        if (!(cond))                                                                                       \
            throw ::test::Failure{std::string(__FILE__) + ":" + std::to_string(__LINE__) + ": " + (msg)}; \
    } while (0)

void log(const std::string &line);

/// A test of a suite: its name, and its body, which throws a Failure.
struct Test
{
    const char *name;
    std::function<void()> run;
};

/// Runs the tests of `suite` named on the command line, or all of them, each between `RUN` and
/// `PASS` or `FAIL`. A failure's message, with its blocks of diagnostics (journals, logs, states),
/// is written where the test fails, framed, after a `FAIL` line that names the test; the output
/// **ends** with the counts, then one `FAILED <suite> <test>` line per failed test, with where it
/// failed: the last lines of a log name the failed tests (#159). Exit status: 0 if every test that
/// ran passed and one ran, else 1.
int runTests(const std::string &suite, const std::vector<Test> &tests, int argc, char **argv);

/// A child process, killed with its process group when destroyed.
class Process
{
    public:
        Process(const std::vector<std::string> &argv, const std::string &out, const std::string &err,
                const std::map<std::string, std::string> &env = {});
        /// The same, its standard output on `out` and its errors on `err`, descriptors of the
        /// caller's (a pipe: the journal of a test).
        Process(const std::vector<std::string> &argv, int out, int err,
                const std::map<std::string, std::string> &env = {});
        ~Process();
        int pid() const
        {
            return m_pid;
        }

    private:
        void spawn(const std::vector<std::string> &argv, int out, int err,
                   const std::map<std::string, std::string> &env);
        int m_pid {-1};
};

/// An LX200 client on a TCP port of the loopback (a relay, the bridge's USB port).
class Lx200
{
    public:
        explicit Lx200(int port);
        ~Lx200();
        /// Sends `frame`, and gathers the reply: up to '#' if `untilHash`, else what comes until
        /// `quiet` passes without a byte.
        std::string ask(const std::string &frame, bool untilHash, std::chrono::milliseconds quiet =
                            std::chrono::milliseconds(300));

    private:
        int m_fd {-1};
};

/// Decodes a :GXAS# reply: 136 base64 characters and '#', 102 bytes whose last is their XOR.
bool validGxas(const std::string &reply, std::vector<uint8_t> &packet);

/// A free TCP port on the loopback.
int freePort();
std::string env(const char *name, const std::string &fallback = std::string());
std::string readFile(const std::string &path);
std::vector<std::string> runLines(const std::string &command);

} // namespace test
