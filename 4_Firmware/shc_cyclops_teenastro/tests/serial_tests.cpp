// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/tests/serial_tests.cpp, the hand controller straight on the board's port
// AUTHOR: engineer
// DATE: 2026-10-16 (#109; the oracle of setup() for a loaded host: 2026-10-16, rework of PR #110; the harness's runner: 2026-10-18, #159)
// STATUS: active
//
// The hand controller of `make serial` (upstream's delays: 30 ms, 80 ms for :GXAS#) on its line to
// the board's hand-controller port itself (--serial, src/serial_link.h), as the minimal image runs it
// on the Pi's UART (#109): here the port is a pseudo-terminal, whose other end — the Wire below —
// carries the bytes to the fake mount's bridge (its `shc` port, at the board's own speed, --speed 1:
// the delays are measured on the wall clock, as on the board) and records the frames on the way.
// The Wire unplugged is the mount switched off: what the hand controller writes is lost, nothing
// comes back.
//
// What these tests hold (the hand controller's code itself is held by liaison_tests, through the relay):
//   - the line: the device opened at 57 600 bauds, 8N1, raw, no flow control, whatever its state
//     before (a pseudo-terminal starts cooked: echo, canonical, output processing);
//   - with the board: setup()'s frames and the board identified, the main page, then only polling,
//     every reply whole and the right one; a key's frames; neither time nor site pushed;
//   - the mount off at start: setup() gives up, the program says so and restarts, and keeps doing so
//     until the mount, switched on, answers: then it is identified, and the main page shows;
//   - a device that cannot be opened: said, and the same restarts.
//
// Environment: SHC, the program of `make serial`; BRIDGE, the fake mount's bridge.
//
//   serial_tests [name...]     runs the named tests, or all of them; exit status 1 if one fails.

#include "shc_rig.h"

#include <TeenAstroCommandDef.h>

#include <arpa/inet.h>
#include <atomic>
#include <cerrno>
#include <chrono>
#include <csignal>
#include <cstdlib>
#include <cstring>
#include <fcntl.h>
#include <functional>
#include <mutex>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <set>
#include <sys/socket.h>
#include <termios.h>
#include <thread>
#include <unistd.h>

using namespace test;
using namespace shc;
using namespace std::chrono;

namespace
{

/// The polling, set aside before the frames are compared with the oracle.
const std::vector<std::string> POLL = {":GXAS#"};

/// The board's setup frames, as liaison_tests' rig gives them to the bridge: an equatorial German
/// mount, latitude 45°, longitude 0°.
const std::vector<std::string> BOARD_SETUP = {":S!3#", ":St+45*00:00#", ":Sg+000*00:00#"};

std::string tmpDir()
{
    char tmpl[] = "/tmp/shc-serial-XXXXXX";
    const char *made = mkdtemp(tmpl);
    CHECK(made != nullptr, "mkdtemp");
    return made;
}

std::string config(const std::string &key)
{
    for (const auto &line : runLines(env("SHC") + " --print-config"))
        if (line.compare(0, key.size() + 1, key + " ") == 0)
            return line.substr(key.size() + 1);
    return std::string();
}

/// The fake mount behind its bridge, at the board's speed; `port()` is its hand-controller port.
class Board
{
    public:
        explicit Board(const std::string &dir)
        {
            const std::string bridge = env("BRIDGE");
            CHECK(!bridge.empty(), "BRIDGE is not set");
            std::vector<std::string> argv = {bridge, "--shc", "127.0.0.1:0", "--speed", "1", "--settle", "15"};
            for (const auto &frame : BOARD_SETUP)
            {
                argv.push_back("--setup");
                argv.push_back(frame);
            }
            m_process.reset(new Process(argv, dir + "/bridge.out", dir + "/bridge.err"));
            const auto deadline = steady_clock::now() + seconds(120);
            while (steady_clock::now() < deadline && m_port == 0)
            {
                const std::string out = readFile(dir + "/bridge.out");
                if (out.find("ready") != std::string::npos)
                {
                    const size_t at = out.find("shc 127.0.0.1:");
                    CHECK(at != std::string::npos, "the bridge's shc port: " + out);
                    m_port = std::atoi(out.c_str() + at + std::strlen("shc 127.0.0.1:"));
                }
                else
                    std::this_thread::sleep_for(milliseconds(50));
            }
            CHECK(m_port > 0, "the bridge did not come up: " + readFile(dir + "/bridge.err"));
            log("  the board is on (the bridge's hand-controller port: " + std::to_string(m_port) + ")");
        }
        int port() const
        {
            return m_port;
        }

    private:
        std::unique_ptr<Process> m_process;
        int m_port {0};
};

/// The cable: a pseudo-terminal, its slave the hand controller's serial device, its master carried
/// to the board's port when plugged; every frame the hand controller writes recorded, with the
/// bytes that come back until the next one. Frame::connection is the plug's number (0: unplugged).
class Wire
{
    public:
        Wire()
        {
            m_master = posix_openpt(O_RDWR | O_NOCTTY | O_CLOEXEC);
            CHECK(m_master >= 0 && grantpt(m_master) == 0 && unlockpt(m_master) == 0, "posix_openpt");
            const char *name = ptsname(m_master);
            CHECK(name != nullptr, "ptsname");
            m_slave = name;
            // Held open by the test, so that the master never reads a hang-up while the hand
            // controller is between two opens (a restart). Its state is the kernel's default: cooked.
            m_hold = ::open(m_slave.c_str(), O_RDWR | O_NOCTTY | O_CLOEXEC);
            CHECK(m_hold >= 0, "opening " + m_slave);
            m_start = steady_clock::now();
            m_pump = std::thread(&Wire::pump, this);
        }
        ~Wire()
        {
            m_stop = true;
            if (m_pump.joinable())
                m_pump.join();
            ::close(m_hold);
            ::close(m_master);
        }
        const std::string &slave() const
        {
            return m_slave;
        }
        /// Plugs the cable into the board's port `port`; returns once it is connected.
        void plug(int port)
        {
            m_want = port;
            const auto deadline = steady_clock::now() + seconds(10);
            while (m_plugged != port && steady_clock::now() < deadline)
                std::this_thread::sleep_for(milliseconds(10));
            CHECK(m_plugged == port, "the wire could not reach the board's port");
        }
        struct termios termios()
        {
            struct termios t {};
            CHECK(tcgetattr(m_master, &t) == 0, "tcgetattr");
            return t;
        }
        std::vector<Frame> frames()
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            return m_frames;
        }
        std::size_t count()
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            return m_frames.size();
        }
        std::vector<Frame> since(std::size_t from)
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            if (from >= m_frames.size())
                return {};
            return std::vector<Frame>(m_frames.begin() + static_cast<long>(from), m_frames.end());
        }
        /// The frames sent while plugged the `n`th time.
        std::vector<Frame> plugged(int n)
        {
            std::vector<Frame> out;
            for (const auto &f : frames())
                if (f.connection == n)
                    out.push_back(f);
            return out;
        }

    private:
        double now() const
        {
            return duration<double, std::milli>(steady_clock::now() - m_start).count();
        }

        void pump()
        {
            int board = -1;
            int plugs = 0;
            std::string frame;
            bool inFrame = false;
            long current = -1;
            char buf[1024];
            while (!m_stop)
            {
                if (m_want != 0 && board < 0)
                {
                    board = ::socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
                    struct sockaddr_in addr {};
                    addr.sin_family = AF_INET;
                    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
                    addr.sin_port = htons(static_cast<uint16_t>(m_want.load()));
                    if (::connect(board, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr)) != 0)
                    {
                        ::close(board);
                        board = -1;
                        std::this_thread::sleep_for(milliseconds(50));
                        continue;
                    }
                    int one = 1;
                    setsockopt(board, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one));
                    ++plugs;
                    m_plugged = m_want.load();
                    log("  wire: plugged into the board's port (plug " + std::to_string(plugs) + ")");
                }
                struct pollfd p[2] {};
                p[0].fd = m_master;
                p[0].events = POLLIN;
                p[1].fd = board;
                p[1].events = POLLIN;
                if (poll(p, board >= 0 ? 2 : 1, 50) <= 0)
                    continue;
                if (p[0].revents & POLLIN)
                {
                    const ssize_t n = ::read(m_master, buf, sizeof(buf));
                    if (n > 0)
                    {
                        const double t = now();
                        const int id = board >= 0 ? plugs : 0;
                        for (ssize_t i = 0; i < n; ++i)
                        {
                            const char c = buf[i];
                            if (!inFrame)
                            {
                                if (c == ':')
                                {
                                    inFrame = true;
                                    frame = ":";
                                }
                                continue;
                            }
                            frame += c;
                            if (c == '#')
                            {
                                inFrame = false;
                                std::lock_guard<std::mutex> lock(m_mutex);
                                m_frames.push_back({t, id, frame, -1, std::string()});
                                current = static_cast<long>(m_frames.size()) - 1;
                            }
                        }
                        if (board >= 0)
                        {
                            for (ssize_t done = 0; done < n;)
                            {
                                const ssize_t w = ::send(board, buf + done, static_cast<size_t>(n - done), MSG_NOSIGNAL);
                                if (w <= 0)
                                    break;
                                done += w;
                            }
                        }
                    }
                }
                else if (p[0].revents & (POLLHUP | POLLERR))
                    std::this_thread::sleep_for(milliseconds(10));
                if (board >= 0 && (p[1].revents & (POLLIN | POLLHUP | POLLERR)))
                {
                    const ssize_t n = ::recv(board, buf, sizeof(buf), 0);
                    if (n <= 0)
                    {
                        log("  wire: the board's port closed");
                        ::close(board);
                        board = -1;
                        m_want = 0;
                        m_plugged = 0;
                        continue;
                    }
                    {
                        std::lock_guard<std::mutex> lock(m_mutex);
                        if (current >= 0)
                        {
                            Frame &f = m_frames[static_cast<std::size_t>(current)];
                            if (f.replyAt < 0)
                                f.replyAt = now();
                            f.reply.append(buf, static_cast<std::size_t>(n));
                        }
                    }
                    for (ssize_t done = 0; done < n;)
                    {
                        const ssize_t w = ::write(m_master, buf + done, static_cast<size_t>(n - done));
                        if (w <= 0)
                            break;
                        done += w;
                    }
                }
            }
            if (board >= 0)
                ::close(board);
        }

        int m_master {-1};
        int m_hold {-1};
        std::string m_slave;
        std::atomic<bool> m_stop {false};
        std::atomic<int> m_want {0};
        std::atomic<int> m_plugged {0};
        std::thread m_pump;
        std::mutex m_mutex;
        std::vector<Frame> m_frames;
        steady_clock::time_point m_start;
};

/// What the program says of itself (`status`: its pid, its restarts), asked again while it restarts:
/// the mount off, it executes itself again about every 7 s, closing its control port each time, and
/// the rig's two attempts can both fall on a restart (on a loaded host, seen once in five).
int askAgain(const std::function<int()> &ask)
{
    for (int attempt = 1;; ++attempt)
    {
        try
        {
            return ask();
        }
        catch (const Failure &)
        {
            if (attempt == 5)
                throw;
            std::this_thread::sleep_for(milliseconds(300));
        }
    }
}
int pidOf(Shc &shc)
{
    return askAgain([&] { return shc.pid(); });
}
int restartsOf(Shc &shc)
{
    return askAgain([&] { return shc.restarts(); });
}

bool mainPage(Shc &shc, milliseconds timeout)
{
    Screen last;
    const bool ok = shc.waitScreen([](const Screen & s)
    {
        return s.has("RA") && s.has("Dec");
    }, timeout, &last);
    if (!ok)
        log("  screen: " + last.dump());
    return ok;
}

/// A frame of the oracle: the frame, and the code that sends it.
struct Expect
{
    std::string frame;
    std::string from;
};

void expectFrames(const std::vector<Frame> &got, const std::vector<Expect> &want, const std::string &what)
{
    const std::vector<Frame> frames = without(got, POLL);
    std::string expected;
    for (const auto &e : want)
        expected += "\n    " + e.frame + "   (" + e.from + ")";
    bool ok = frames.size() == want.size();
    for (std::size_t i = 0; ok && i < want.size(); ++i)
        ok = frames[i].text == want[i].frame;
    CHECK(ok, what + ": the hand controller's frames (polling set aside):" + show(frames) + "\n  expected:" + expected);
    log("  " + what + ": " + std::to_string(frames.size()) + " frames, as the oracle says");
}

/// The frames of a snapshot whose replies are complete: all but the last. The hand controller keeps
/// polling while a test reads the wire, and the last frame's reply may still be on its way (a
/// :GXAS# reply takes about 24 ms at 57 600 bauds): cut there, it would read as garbled (CI run 1884).
std::vector<Frame> settled(std::vector<Frame> frames)
{
    if (!frames.empty())
        frames.pop_back();
    return frames;
}

/// The frames the board never answers: the focuser's probe (the board has no focuser).
const std::vector<std::string> UNANSWERED = {":Fa#"};

/// Every frame got the reply of its form (CommandMeta.h, getReplyType), whole, and nothing more;
/// :GXAS#'s a valid state packet; the frames of UNANSWERED nothing. Read on the bytes the board sent,
/// in order: the Wire files the bytes under the last frame written when they arrive, and on a real
/// line with upstream's delays a reply can arrive after the hand controller gave up on it (30 ms, 80
/// ms for :GXAS#: the host held the bridge or the program up) — it is then filed, and read by
/// LX200Client, as the next frame's, as on the board (README, « Delays »). So the replies are cut out
/// of the stream frame by frame, each by its form: none lost, none garbled, no byte left over. Those
/// that came late are counted and reported. Returns each frame's reply, as cut out.
std::vector<std::string> expectReplies(const std::vector<Frame> &frames, const std::string &what)
{
    std::string stream;
    for (const auto &f : frames)
        stream += f.reply;
    std::size_t pos = 0;
    int late = 0;
    double longest = 0;
    std::vector<std::string> replies;
    for (const auto &f : frames)
    {
        const CMDREPLY form = getReplyType(f.text.c_str());
        std::string got;
        bool ok = true;
        const bool unanswered = !starting({f}, UNANSWERED).empty();
        if (unanswered)
            got.clear();
        else if (f.text == ":GXAS#")
        {
            got = stream.substr(pos, 137);
            std::vector<uint8_t> packet;
            ok = validGxas(got, packet);
        }
        else if (form == CMDR_SHORT || form == CMDR_SHORT_BOOL)
        {
            got = stream.substr(pos, 1);
            ok = got.size() == 1;
        }
        else if (form == CMDR_LONG)
        {
            const std::size_t hash = stream.find('#', pos);
            ok = hash != std::string::npos;
            if (ok)
                got = stream.substr(pos, hash - pos + 1);
        }
        CHECK(ok, what + ": the reply to " + f.text + " is not the reply of its form, read in order in the board's bytes:" +
              show({f}) + "\n    from byte " + std::to_string(pos) + " of " + std::to_string(stream.size()));
        pos += got.size();
        replies.push_back(got);
        if (got != f.reply)
            ++late;
        else if (f.replyAt >= 0)
            longest = std::max(longest, f.replyAt - f.t);
    }
    CHECK(pos == stream.size(), what + ": " + std::to_string(stream.size() - pos) + " bytes from the board beyond the replies");
    log("  " + what + ": " + std::to_string(frames.size()) + " replies, each whole and the right one, nothing more; " +
        std::to_string(late) + " frames whose bytes arrived under another frame (a reply late past the hand " +
        "controller's delay, read with the next frame); the longest on time came " +
        std::to_string(static_cast<int>(longest)) + " ms after its frame");
    return replies;
}

/// setup()'s frames (SmartController.cpp:8-185), as liaison_tests.cpp's STARTUP: the board identified,
/// then the focuser probed three times (the board has none: no reply), then setup()'s :GXAS#.
const std::vector<Expect> STARTUP = {
    {":GVP#", "SmartController.cpp:104 updateV -> TeenAstroMountStatus.cpp:201 -> LX200Client.cpp:237"},
    {":GVN#", "TeenAstroMountStatus.cpp:203 -> LX200Client.cpp:238"},
    {":GVD#", "TeenAstroMountStatus.cpp:204 -> LX200Client.cpp:239"},
    {":GVB#", "TeenAstroMountStatus.cpp:205 -> LX200Client.cpp:240"},
    {":GVb#", "TeenAstroMountStatus.cpp:206 -> LX200Client.cpp:241"},
    {":Fa#", "SmartController.cpp:129 findFocuser -> TeenAstroMountStatus.cpp:672 -> LX200Client.cpp:316 (try 1 of 3)"},
    {":Fa#", "TeenAstroMountStatus.cpp:672 (try 2)"},
    {":Fa#", "TeenAstroMountStatus.cpp:672 (try 3)"},
};

/// The identification that succeeded: setup()'s frames, then its :GXAS#, the last run of them in
/// `all` (an attempt before it may have failed: the mount off, or a reply late past the 30 ms); the
/// board identified by the replies read in order in all the board's bytes (expectReplies: a late
/// reply of a failed attempt may be filed under the run's first frame) — its product and version.
void expectIdentified(const std::vector<Frame> &all, const std::string &what)
{
    std::size_t at = all.size();
    for (std::size_t i = 0; i + STARTUP.size() < all.size(); ++i)
    {
        bool match = all[i + STARTUP.size()].text == ":GXAS#";
        for (std::size_t k = 0; match && k < STARTUP.size(); ++k)
            match = all[i + k].text == STARTUP[k].frame;
        if (match)
            at = i;
    }
    CHECK(at < all.size(), what + ": setup()'s frames, then its :GXAS#, are not among the frames:" + show(all));
    expectFrames(std::vector<Frame>(all.begin() + static_cast<long>(at), all.begin() + static_cast<long>(at + STARTUP.size())),
                 STARTUP, what);
    const std::vector<std::string> replies = expectReplies(settled(all), what);
    CHECK(replies[at] == "TeenAstro#" && replies[at + 1] == "1.6.12#", what + ": the board identified: " + replies[at] +
          " " + replies[at + 1]);
}

void expectNoTimeNorSite(Wire &wire, const std::string &what)
{
    const auto pushed = starting(wire.frames(), timeAndSiteFrames());
    CHECK(pushed.empty(), what + ": the hand controller pushed the date, the time or the site:" + show(pushed));
    log("  " + what + ": neither date, nor time, nor site pushed");
}

// ================================================================================================

/// The program of `make serial`: upstream's delays, the board's rate.
void serial_build()
{
    CHECK(config("timeout_ms") == "30", "the instance's delay is " + config("timeout_ms") + " ms, not upstream's 30");
    CHECK(config("gxas_timeout_ms") == "80", ":GXAS#'s delay is " + config("gxas_timeout_ms") +
          " ms, not upstream's 80");
    CHECK(config("serial_baud") == "57600", "the line's rate is " + config("serial_baud") + ", not 57600");
    log("  delays 30 ms and 80 ms for :GXAS# (upstream's), 57 600 bauds");
}

/// The mount on: the line set to 57 600 bauds 8N1 raw; the board identified, the main page, then only
/// polling, every reply whole; the joystick up held and released: :Mn#, :Qn#; neither time nor site.
void serial_startup()
{
    const std::string dir = tmpDir();
    Board board(dir);
    Wire wire;
    const struct termios before = wire.termios();
    CHECK((before.c_lflag & (ICANON | ECHO)) != 0, "the pseudo-terminal does not start cooked");
    wire.plug(board.port());
    Shc shc(dir, {"--serial", wire.slave()}, userEeprom());
    CHECK(shc.waitLog("shc: setup done", seconds(60)), "the hand controller's setup did not end: " + shc.log());
    CHECK(mainPage(shc, seconds(30)), "the main page did not show");

    const struct termios t = wire.termios();
    CHECK(cfgetospeed(&t) == B57600 && cfgetispeed(&t) == B57600, "the line is not at 57 600 bauds");
    CHECK((t.c_cflag & CSIZE) == CS8 && (t.c_cflag & (PARENB | CSTOPB | CRTSCTS)) == 0, "the line is not 8N1 "
          "without flow control");
    CHECK((t.c_cflag & (CLOCAL | CREAD)) == (CLOCAL | CREAD), "the line does not ignore the modem lines");
    CHECK((t.c_lflag & (ICANON | ECHO | ECHONL | ISIG | IEXTEN)) == 0 && (t.c_oflag & OPOST) == 0 &&
          (t.c_iflag & (ICRNL | INLCR | IGNCR | ISTRIP | IXON | IXOFF)) == 0, "the line is not raw");
    log("  the line: 57 600 bauds, 8N1, raw, no flow control");

    expectIdentified(wire.frames(), "setup");
    const std::size_t from = wire.count();
    std::this_thread::sleep_for(seconds(5));
    const auto later = wire.since(from);
    expectFrames(later, {}, "after setup, only polling");
    CHECK(later.size() >= 5, "the main page does not poll: " + std::to_string(later.size()) + " frames in 5 s");
    expectReplies(settled(later), "polling");
    CHECK(mainPage(shc, seconds(5)), "the main page is gone after the polling");

    const std::size_t move = wire.count();
    shc.hold("up", 100);
    std::this_thread::sleep_for(seconds(1));
    shc.up("up");
    std::this_thread::sleep_for(seconds(1));
    expectFrames(wire.since(move), {
        {":Mn#", "SmartController.cpp:603 manualMove, N pressed -> LX200Client.cpp:753"},
        {":Qn#", "SmartController.cpp:578 manualMove, N released -> LX200Client.cpp:757"},
    }, "the joystick up");
    expectReplies(settled(wire.since(move)), "the joystick up");
    expectNoTimeNorSite(wire, "startup");
    CHECK(shc.restarts() == 0, "the hand controller restarted");
    CHECK(shc.log().find("shc: restart ") == std::string::npos, "a restart in the log: " + shc.log());
}

/// The mount off when the hand controller starts: setup() gives up, the program says so and restarts,
/// again and again, the same process; the mount switched on: identified, the main page.
void serial_mount_off_then_on()
{
    const std::string dir = tmpDir();
    Wire wire;
    Shc shc(dir, {"--serial", wire.slave()}, userEeprom());
    const int pid = pidOf(shc);
    CHECK(shc.waitLog("shc: the main unit was not identified", seconds(30)), "the failed identification is not "
          "said: " + shc.log());
    CHECK(shc.waitLog("shc: restart 1: the main unit not identified by setup()", seconds(10)),
          "no restart after the failed identification: " + shc.log());
    CHECK(shc.waitLog("shc: restart 2: the main unit not identified by setup()", seconds(30)),
          "no second restart while the mount is off: " + shc.log());
    const auto off = wire.frames();
    CHECK(!off.empty() && starting(off, {":GVP#"}).size() == off.size(), "the mount off, setup() sends :GVP# "
          "alone:" + show(off));
    CHECK(starting(off, {":GVP#"}).size() >= 20, "fewer than ten :GVP# per setup(): " + std::to_string(off.size()));
    log("  the mount off: " + std::to_string(off.size()) + " :GVP# unanswered, " + std::to_string(restartsOf(shc)) +
        " restarts so far");
    CHECK(pidOf(shc) == pid, "the restarts are not the same process executed again");

    Board board(dir);
    wire.plug(board.port());
    const int before = restartsOf(shc);
    const auto deadline = steady_clock::now() + seconds(90);
    while (steady_clock::now() < deadline && shc.log().find("shc: setup done") == std::string::npos)
        std::this_thread::sleep_for(milliseconds(200));
    CHECK(shc.log().find("shc: setup done") != std::string::npos, "the mount on, setup() did not end: " + shc.log());
    CHECK(mainPage(shc, seconds(30)), "the main page did not show");
    expectIdentified(wire.plugged(1), "the mount switched on");
    CHECK(pidOf(shc) == pid && restartsOf(shc) >= before && restartsOf(shc) <= before + 1,
          "the hand controller restarted after it identified the board: " + std::to_string(restartsOf(shc)));
    log("  the mount on: identified after " + std::to_string(restartsOf(shc)) + " restarts, the main page shown");
    expectNoTimeNorSite(wire, "the mount off, then on");
}

/// The oracle of the replies itself, on frames written here: a :GXAS# reply late past the delay,
/// filed under the next frame, passes; a byte lost, a byte more, a reply garbled fail.
void serial_reply_oracle()
{
    // A valid :GXAS# packet: 102 zero bytes (the last, the XOR of the others, is 0), in base64.
    const std::string packet = std::string(136, 'A') + "#";
    std::vector<uint8_t> decoded;
    CHECK(validGxas(packet, decoded), "the oracle's own packet is not valid");
    const std::vector<Frame> late = {
        {0, 1, ":GXAS#", -1, ""},
        {90, 1, ":GXAS#", 91, packet + packet},
        {120, 1, ":GVP#", 121, "TeenAstro#"},
    };
    expectReplies(late, "a late reply");
    auto refused = [](const std::vector<Frame> &frames, const std::string &what)
    {
        bool failed = false;
        try
        {
            expectReplies(frames, what);
        }
        catch (const Failure &)
        {
            failed = true;
        }
        CHECK(failed, "the oracle of the replies let pass " + what);
        log("  " + what + ": refused");
    };
    refused({{0, 1, ":GXAS#", 1, packet.substr(1)}}, "a byte lost");
    refused({{0, 1, ":GXAS#", 1, packet + "#"}}, "a byte more");
    refused({{0, 1, ":GXAS#", 1, "B" + packet.substr(1)}, {90, 1, ":GVP#", 91, "TeenAstro#"}}, "a packet garbled");
    refused({{0, 1, ":GVP#", -1, ""}}, "a reply missing");
}

/// A device that cannot be opened: said, then the same restarts as a mount off.
void serial_no_device()
{
    const std::string dir = tmpDir();
    Shc shc(dir, {"--serial", dir + "/no-such-tty"}, userEeprom());
    CHECK(shc.waitLog("cannot be opened", seconds(10)), "the missing device is not said: " + shc.log());
    CHECK(shc.waitLog("shc: restart 1: the main unit not identified by setup()", seconds(30)),
          "no restart: " + shc.log());
    log("  the missing device said, the program restarted");
}

} // namespace

int main(int argc, char **argv)
{
    std::signal(SIGPIPE, SIG_IGN);
    const std::vector<Test> tests =
    {
        {"serial_build", serial_build},
        {"serial_reply_oracle", serial_reply_oracle},
        {"serial_startup", serial_startup},
        {"serial_mount_off_then_on", serial_mount_off_then_on},
        {"serial_no_device", serial_no_device},
    };
    // `none`: none of them (SERIAL_TESTS=none, the Makefile).
    for (int i = 1; i < argc; ++i)
        if (std::string(argv[i]) == "none")
            return 0;
    return runTests("serial_tests", tests, argc, argv);
}
