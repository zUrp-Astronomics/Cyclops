// The hand controller's own units that need no rig (#392):
//   - dtostrf (shim/dtostrf.h): every call upstream makes, its buffer and its width and precision
//     copied here by hand from upstream at efe66bd, holds the bound; the bound is never passed, for
//     any value — the infinities, NaN, the largest magnitudes —, the bytes past it untouched; the
//     values upstream shows are written as sprintf writes them; a value too long for the bound is
//     `?`, not a number cut short;
//   - the numbers read (src/numbers.h): whole and in range, or refused;
//   - the EEPROM's commit (shim/eeprom.cpp): its file replaced and read again; a commit that
//     cannot write its file, or cannot replace it, returns false and says it (the directory's sync
//     after the rename cannot be made to fail here: read in shim/eeprom.cpp);
//   - the program's options and environment (SHC, the program): `4031x`, a port out of range, a
//     name for the relay's host, a --sim-control that is not a port are refused with status 2 and
//     said; CYCLOPS_SHC_RESTARTS that is not a count is said and taken as 0, and the simulated
//     HAT's status reports that same count (`3x`: 0).
//
// Environment: SHC, the program (the checks of the program are skipped, and fail, without it).
//
//   unit_tests       exit status 1 if a check fails

#include "dtostrf.h"
#include "EEPROM.h"
#include "journal.h"
#include "numbers.h"

#include <cerrno>
#include <chrono>
#include <climits>
#include <cmath>
#include <csignal>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fcntl.h>
#include <fstream>
#include <functional>
#include <limits>
#include <arpa/inet.h>
#include <map>
#include <netinet/in.h>
#include <poll.h>
#include <sstream>
#include <string>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <thread>
#include <unistd.h>
#include <vector>

namespace
{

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

std::string readFile(const std::string &path)
{
    std::stringstream s;
    s << std::ifstream(path).rdbuf();
    return s.str();
}

// --- dtostrf ---------------------------------------------------------------------------------

/// A call of dtostrf in upstream (efe66bd): where, its buffer's size, its width and precision.
struct Site
{
    const char *where;
    int buffer;
    signed char width;
    unsigned char precision;
};

// Copied by hand from upstream/libraries/U8g2ext/src/u8g2_ext_catalog.cpp (line[32] at :97) and
// u8g2_ext_input.cpp (static char outstr[15] at :180, dtostrf at :253, with the len and dec of
// every call of UserInterfaceInputValueFloat(Incr) in upstream/TeenAstroSHC/*.cpp).
const Site SITES[] = {
    {"u8g2_ext_catalog.cpp:196 line[32]", 32, 4, 1},
    {"u8g2_ext_catalog.cpp:201 mfs[8]", 8, 4, 1},
    {"u8g2_ext_catalog.cpp:202 mf2s[8]", 8, 4, 1},
    {"u8g2_ext_catalog.cpp:229 seps[16]", 16, 5, 1},
    {"u8g2_ext_catalog.cpp:246 pers[16]", 16, 7, 2},
    {"u8g2_ext_catalog.cpp:247 pers[16]", 16, 7, 1},
    {"u8g2_ext_catalog.cpp:307 line[32]", 32, 3, 1},
    {"Settings_Focuser.cpp:136-237 outstr[15]", 15, 5, 0},
    {"Settings_Focuser.cpp:259 outstr[15]", 15, 3, 0},
    {"Settings_Focuser.cpp:284 outstr[15]", 15, 10, 0},
    {"Settings_Mount.cpp:239 outstr[15]", 15, 4, 2},
    {"Settings_Mount.cpp:281 outstr[15]", 15, 6, 4},
    {"Actions_Tel.cpp:480, 490 outstr[15]", 15, 6, 3},
    {"Actions_Focuser.cpp:85, 95 outstr[15]", 15, 5, 0},
    {"Settings_TimeSite.cpp:159 outstr[15]", 15, 3, 1},
    {"Settings_TimeSite.cpp:230 outstr[15]", 15, 2, 0},
    {"Settings_Motor.cpp:106 outstr[15]", 15, 4, 0},
    {"Settings_Motor.cpp:121 outstr[15]", 15, 2, 0},
    {"Settings_Motor.cpp:136 outstr[15]", 15, 8, 3},
    {"Settings_Motor.cpp:151 outstr[15]", 15, 3, 0},
    {"Settings_Motor.cpp:244 outstr[15]", 15, 5, 2},
    {"Settings_Limits.cpp:64-148 outstr[15]", 15, 2, 0},
    {"Settings_Limits.cpp:103 outstr[15]", 15, 2, 1},
    {"Settings_Limits.cpp:286 outstr[15]", 15, 3, 1},
    {"Settings_Motors.cpp:109 outstr[15]", 15, 4, 1},
    {"Settings_Motors.cpp:166, 177 outstr[15]", 15, 4, 0},
    {"Settings_Motors.cpp:259 outstr[15]", 15, 1, 0},
};

/// dtostrf into a buffer of 512 bytes filled with 0x5a: the text, and how many bytes were touched
/// (the last byte that is not 0x5a, + 1).
std::string call(double value, signed char width, unsigned char precision, int &touched)
{
    char buf[512];
    std::memset(buf, 0x5a, sizeof(buf));
    dtostrf(value, width, precision, buf);
    touched = 0;
    for (int i = 0; i < static_cast<int>(sizeof(buf)); ++i)
        if (static_cast<unsigned char>(buf[i]) != 0x5a)
            touched = i + 1;
    return std::string(buf);
}

void dtostrfTests()
{
    for (const Site &site : SITES)
        check(dtostrf_bound(site.width, site.precision) <= site.buffer,
              std::string("dtostrf's bound fits the buffer of ") + site.where + ": " +
              std::to_string(dtostrf_bound(site.width, site.precision)) + " <= " + std::to_string(site.buffer));

    const double hard[] = {std::numeric_limits<double>::infinity(), -std::numeric_limits<double>::infinity(),
                           std::numeric_limits<double>::quiet_NaN(), -std::numeric_limits<double>::quiet_NaN(),
                           std::numeric_limits<double>::max(), -std::numeric_limits<double>::max(),
                           std::numeric_limits<float>::max(), -std::numeric_limits<float>::max(), 1e10, -1e10,
                           123456789.0, 99999.95, -0.0, 0.0, std::numeric_limits<double>::denorm_min()
                          };
    const signed char widths[] = {-128, -10, -1, 0, 1, 2, 3, 4, 5, 7, 8, 10, 20, 127};
    const unsigned char precisions[] = {0, 1, 2, 3, 4, 10, 255};
    bool bounded = true;
    std::string worst;
    for (double v : hard)
        for (signed char w : widths)
            for (unsigned char p : precisions)
            {
                int touched = 0;
                const std::string text = call(v, w, p, touched);
                if (touched > dtostrf_bound(w, p) || static_cast<int>(text.size()) + 1 != touched)
                {
                    bounded = false;
                    worst = std::to_string(v) + " width " + std::to_string(w) + " precision " + std::to_string(p) +
                            ": " + std::to_string(touched) + " bytes for a bound of " +
                            std::to_string(dtostrf_bound(w, p));
                }
            }
    check(bounded, "dtostrf never writes past its bound, for the infinities, NaN, the largest magnitudes, any "
          "width and precision" + (worst.empty() ? std::string() : ": " + worst));

    // Each site's own buffer, for those values: never past it.
    bool sitesHold = true;
    for (const Site &site : SITES)
        for (double v : hard)
        {
            int touched = 0;
            call(v, site.width, site.precision, touched);
            sitesHold = sitesHold && touched <= site.buffer;
        }
    check(sitesHold, "at every site of upstream, any value stays in its buffer");

    // The values upstream shows, as sprintf writes them.
    struct Shown
    {
        double value;
        signed char width;
        unsigned char precision;
        const char *text;
    };
    const Shown shown[] = {
        {3.5, 4, 1, " 3.5"}, {-1.5, 4, 1, "-1.5"}, {12.3, 4, 1, "12.3"}, {-26.7, 4, 1, "-26.7"},
        {2.5, 5, 1, "  2.5"}, {9.99, 7, 2, "   9.99"}, {3186.6, 7, 1, " 3186.6"}, {7.0, 3, 1, "7.0"},
        {60000.0, 8, 3, "60000.000"}, {160.0, 10, 0, "       160"}, {8000.0, 2, 0, "8000"}, {1.9999, 6, 4, "1.9999"},
        {3600.0, 5, 2, "3600.00"}, {65535.0, 5, 0, "65535"}, {0.5, 4, 2, "0.50"}, {-12.0, 3, 1, "-12.0"},
        {3.5, -6, 1, "3.5   "},
    };
    for (const Shown &s : shown)
    {
        int touched = 0;
        const std::string text = call(s.value, s.width, s.precision, touched);
        check(text == s.text, "dtostrf(" + std::to_string(s.value) + ", " + std::to_string(s.width) + ", " +
              std::to_string(s.precision) + ") is \"" + s.text + "\": \"" + text + "\"");
    }

    // Too long for the bound: `?` in the field, never a number cut short.
    int touched = 0;
    check(call(123456789.0, 4, 1, touched) == "   ?", "a value too long for the bound is `?` in its field: \"" +
          call(123456789.0, 4, 1, touched) + "\"");
    check(call(1e300, -3, 0, touched) == "?  ", "left-aligned: \"" + call(1e300, -3, 0, touched) + "\"");
    check(call(std::numeric_limits<double>::infinity(), 4, 1, touched) == " inf" &&
          call(std::numeric_limits<double>::quiet_NaN(), 4, 1, touched) == " nan",
          "the infinities and NaN, as the C library writes them");
}

// --- numbers ---------------------------------------------------------------------------------

void numbersTests()
{
    struct Case
    {
        const char *text;
        long lo, hi;
        bool ok;
        long value;
    };
    const Case cases[] = {
        {"4031", 1, 65535, true, 4031}, {"1", 1, 65535, true, 1}, {"65535", 1, 65535, true, 65535},
        {"+42", 0, 100, true, 42}, {"-5", -10, 10, true, -5}, {"0", 0, INT_MAX, true, 0},
        {"2147483647", 0, INT_MAX, true, INT_MAX},
        {"4031x", 1, 65535, false, 0}, {"x4031", 1, 65535, false, 0}, {" 4031", 1, 65535, false, 0},
        {"4031 ", 1, 65535, false, 0}, {"", 1, 65535, false, 0}, {"-", 1, 65535, false, 0}, {"+", 1, 65535, false, 0},
        {"0x10", 0, 100, false, 0}, {"65536", 1, 65535, false, 0}, {"0", 1, 65535, false, 0},
        {"-1", 0, INT_MAX, false, 0}, {"2147483648", 0, INT_MAX, false, 0},
        {"99999999999999999999999", 0, INT_MAX, false, 0}, {"-99999999999999999999999", LONG_MIN, 0, false, 0},
        {"12.5", 0, 100, false, 0},
    };
    for (const Case &c : cases)
    {
        long out = -777;
        const bool ok = numbers::parse(c.text, c.lo, c.hi, out);
        check(ok == c.ok && (ok ? out == c.value : out == -777),
              std::string("\"") + c.text + "\" in [" + std::to_string(c.lo) + ", " + std::to_string(c.hi) + "]: " +
              (c.ok ? "taken, " + std::to_string(c.value) : std::string("refused, untouched")));
    }
    long out = 0;
    check(!numbers::parse(nullptr, 0, 1, out), "no text: refused");
}

// --- the EEPROM's commit -----------------------------------------------------------------------

void eepromTests(const std::string &dir, const std::string &journalPath)
{
    EEPROMClass e;
    const std::string path = dir + "/eeprom.bin";
    e.setPath(path);
    e.begin(1024);
    e.write(21, 7);
    e.write(1023, 9);
    check(e.commit(), "a commit into a directory that takes it: true");
    struct stat st {};
    check(stat(path.c_str(), &st) == 0 && st.st_size == 1024 && stat((path + ".new").c_str(), &st) != 0,
          "the file replaced, 1024 bytes, no temporary left");
    EEPROMClass again;
    again.setPath(path);
    again.begin(1024);
    check(again.read(21) == 7 && again.read(1023) == 9 && again.read(20) == EEPROMClass::FRESH_CONTRAST,
          "read again: the bytes committed, the new card's contrast with them");

    EEPROMClass nowhere;
    nowhere.setPath(dir + "/missing/eeprom.bin");
    nowhere.begin(1024);
    const bool wroteNowhere = nowhere.commit();

    // The file's path is a directory: the rename fails.
    const std::string busy = dir + "/busy";
    mkdir(busy.c_str(), 0700);
    EEPROMClass blocked;
    blocked.setPath(busy);
    blocked.begin(1024);
    blocked.write(0, 1);
    const bool replacedBusy = blocked.commit();
    journal::flush(2000);
    const std::string said = readFile(journalPath);
    check(!wroteNowhere && said.find("shc: EEPROM: cannot write " + dir + "/missing/eeprom.bin.new") != std::string::npos &&
          said.find("not committed") != std::string::npos,
          "a commit that cannot write its file: false, said");
    check(!replacedBusy && said.find("shc: EEPROM: cannot replace " + busy) != std::string::npos,
          "a commit that cannot replace its file: false, said");
    check(stat((busy + ".new").c_str(), &st) != 0, "its temporary file removed");
}

// --- the program's options and environment -----------------------------------------------------

/// Runs SHC with `args` (and `env` added), its standard output and errors into `log`; if
/// `untilFragment` is given, once the log has it (10 s at most), runs `during`, then kills it;
/// returns its exit status (-1 if killed, -2 if it did not end within 10 s and was killed).
int run(const std::vector<std::string> &args, const std::map<std::string, std::string> &env, const std::string &log,
        const std::string &untilFragment = std::string(), const std::function<void()> &during = [] {})
{
    const char *shc = std::getenv("SHC");
    // Emptied before the program starts: the last run's lines are not read for this one's.
    const int fd = ::open(log.c_str(), O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0600);
    const pid_t pid = fork();
    if (pid == 0)
    {
        std::signal(SIGPIPE, SIG_DFL);
        dup2(fd, 1);
        dup2(fd, 2);
        for (const auto &kv : env)
            setenv(kv.first.c_str(), kv.second.c_str(), 1);
        std::vector<char *> argv;
        argv.push_back(const_cast<char *>(shc));
        for (const auto &a : args)
            argv.push_back(const_cast<char *>(a.c_str()));
        argv.push_back(nullptr);
        execv(shc, argv.data());
        _exit(127);
    }
    ::close(fd);
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(10);
    while (std::chrono::steady_clock::now() < deadline)
    {
        int status = 0;
        if (waitpid(pid, &status, WNOHANG) == pid)
            return WIFEXITED(status) ? WEXITSTATUS(status) : -1;
        if (!untilFragment.empty() && readFile(log).find(untilFragment) != std::string::npos)
        {
            during();
            kill(pid, SIGKILL);
            waitpid(pid, &status, 0);
            return -1;
        }
        std::this_thread::sleep_for(std::chrono::milliseconds(20));
    }
    kill(pid, SIGKILL);
    int status = 0;
    waitpid(pid, &status, 0);
    return -2;
}

void programTests(const std::string &dir)
{
    const char *shc = std::getenv("SHC");
    check(shc != nullptr && access(shc, X_OK) == 0, "SHC, the program, is given");
    if (shc == nullptr || access(shc, X_OK) != 0)
        return;
    const std::string log = dir + "/shc.log";
    const std::string eeprom = dir + "/shc-eeprom.bin";
    struct Refused
    {
        std::vector<std::string> args;
        const char *said;
    };
    const Refused refused[] = {
        {{"--relay", "127.0.0.1:4031x"}, "shc: --relay 127.0.0.1:4031x: expected HOST:PORT"},
        {{"--relay", "127.0.0.1:65536"}, "shc: --relay 127.0.0.1:65536: expected HOST:PORT"},
        {{"--relay", "127.0.0.1:99999999999999999999"}, "shc: --relay 127.0.0.1:99999999999999999999: expected"},
        {{"--relay", "127.0.0.1:0"}, "shc: --relay 127.0.0.1:0: expected"},
        {{"--relay", "127.0.0.1:"}, "shc: --relay 127.0.0.1:: expected"},
        {{"--relay", "localhost:4031"}, "shc: --relay localhost:4031: expected HOST:PORT, HOST an IPv4 address"},
        {{"--hat", "sim", "--sim-control", "12x"}, "shc: --sim-control 12x: expected a port"},
        {{"--hat", "sim", "--sim-control", "4294967297"}, "shc: --sim-control 4294967297: expected a port"},
    };
    for (const Refused &r : refused)
    {
        std::vector<std::string> args = r.args;
        args.push_back("--eeprom");
        args.push_back(eeprom);
        const int status = run(args, {}, log);
        const std::string said = readFile(log);
        std::string shown;
        for (const auto &a : r.args)
            shown += " " + a;
        check(status == 2 && said.find(r.said) != std::string::npos,
              "refused, status 2, said:" + shown + " (status " + std::to_string(status) + ": " + said + ")");
    }

    // CYCLOPS_SHC_RESTARTS, read at the start: said and taken as 0 if it is not a count. The program
    // runs on (its relay a closed port, its HAT the Pi's, absent here: said, and nothing more), and
    // is killed once it has said its start.
    struct Restarts
    {
        const char *value;
        const char *said;
        const char *counted;
    };
    const Restarts restarts[] = {
        {"abc", "shc: CYCLOPS_SHC_RESTARTS=abc is not a count from 0 to 2147483647: taken as 0", "restarts so far 0"},
        {"3x", "shc: CYCLOPS_SHC_RESTARTS=3x is not a count", "restarts so far 0"},
        {"-1", "shc: CYCLOPS_SHC_RESTARTS=-1 is not a count", "restarts so far 0"},
        {"99999999999999999999", "shc: CYCLOPS_SHC_RESTARTS=99999999999999999999 is not a count", "restarts so far 0"},
        {"2147483647", nullptr, "restarts so far 2147483647"},
        {"12", nullptr, "restarts so far 12"},
    };
    for (const Restarts &r : restarts)
    {
        const int status = run({"--hat", "linux", "--relay", "127.0.0.1:1", "--eeprom", eeprom},
                               {{"CYCLOPS_SHC_RESTARTS", r.value}}, log, r.counted);
        const std::string said = readFile(log);
        const bool saysIt = r.said == nullptr ? said.find("CYCLOPS_SHC_RESTARTS") == std::string::npos :
                            said.find(r.said) != std::string::npos;
        check(status == -1 && saysIt && said.find(r.counted) != std::string::npos,
              std::string("CYCLOPS_SHC_RESTARTS=") + r.value + ": " + (r.said ? "said, " : "taken, ") + r.counted +
              " (" + said.substr(0, 600) + ")");
    }
}

/// A free TCP port on the loopback.
int freePort()
{
    const int fd = ::socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
    struct sockaddr_in addr {};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    socklen_t len = sizeof(addr);
    ::bind(fd, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr));
    getsockname(fd, reinterpret_cast<struct sockaddr *>(&addr), &len);
    ::close(fd);
    return ntohs(addr.sin_port);
}

/// One line asked on the simulated HAT's control port, its reply up to '\n' (5 s at most).
std::string askSim(int port, const std::string &line)
{
    const int fd = ::socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
    struct sockaddr_in addr {};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons(static_cast<uint16_t>(port));
    std::string reply;
    if (::connect(fd, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr)) == 0)
    {
        const std::string out = line + "\n";
        ::send(fd, out.data(), out.size(), MSG_NOSIGNAL);
        char buf[256];
        struct pollfd p {};
        p.fd = fd;
        p.events = POLLIN;
        while (reply.find('\n') == std::string::npos && poll(&p, 1, 5000) > 0)
        {
            const ssize_t n = ::recv(fd, buf, sizeof(buf), 0);
            if (n <= 0)
                break;
            reply.append(buf, static_cast<std::size_t>(n));
        }
    }
    ::close(fd);
    return reply;
}

/// The simulated HAT reports the program's own count of its restarts (#392: it read
/// CYCLOPS_SHC_RESTARTS by atoi, `3x` giving 3 where the program counts 0).
void simRestartsTests(const std::string &dir)
{
    const char *shc = std::getenv("SHC");
    if (shc == nullptr || access(shc, X_OK) != 0)
        return;
    const std::string log = dir + "/shc-sim.log";
    const std::pair<const char *, const char *> cases[] = {{"3x", "restarts 0 "}, {"99999999999999999999", "restarts 0 "},
        {"12", "restarts 12 "}
    };
    for (const auto &c : cases)
    {
        const int port = freePort();
        std::string status;
        run({"--hat", "sim", "--sim-control", std::to_string(port), "--relay", "127.0.0.1:1", "--eeprom",
             dir + "/shc-sim-eeprom.bin"}, {{"CYCLOPS_SHC_RESTARTS", c.first}}, log, "shc: sim: control on", [&]
        {
            status = askSim(port, "status");
        });
        check(status.find(c.second) != std::string::npos,
              std::string("CYCLOPS_SHC_RESTARTS=") + c.first + ", the simulated HAT's status: `" + c.second +
              "...`: " + status);
    }
}

} // namespace

int main()
{
    char dirTemplate[] = "/tmp/shc-unit-XXXXXX";
    const char *made = mkdtemp(dirTemplate);
    if (made == nullptr)
    {
        std::printf("FAIL mkdtemp\n");
        return 1;
    }
    const std::string dir = made;

    dtostrfTests();
    numbersTests();

    // The journal of this process's EEPROM: its standard error, into a file.
    const std::string journalPath = dir + "/journal";
    const int journalFd = ::open(journalPath.c_str(), O_WRONLY | O_CREAT | O_TRUNC, 0600);
    const int savedErr = dup(2);
    dup2(journalFd, 2);
    journal::start();
    eepromTests(dir, journalPath);
    journal::flush(2000);
    dup2(savedErr, 2);

    programTests(dir);
    simRestartsTests(dir);

    std::printf("%d failed\n", g_failed);
    if (g_failed > 0)
        std::printf("the EEPROM's journal:\n%s", readFile(journalPath).c_str());
    for (const auto &what : g_failures)
        std::printf("FAILED unit_tests %s\n", what.c_str());
    return g_failed == 0 ? 0 : 1;
}
