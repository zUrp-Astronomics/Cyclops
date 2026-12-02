// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/tests/liaison_tests.cpp, the hand controller through the liaison
// AUTHOR: engineer
// DATE: 2026-10-17 (the probe's reconnection and its orders, the harness's runner, the replies of a snapshot but its last: 2026-10-18, #159; the hello in protocol 2.0: 2026-10-21, #310)
// STATUS: active
//
// TeenAstro's hand controller, ported to Linux, on the simulated HAT, driving the fake mount through
// **the liaison** (`4_Firmware/liaison/`, #147, point 1c), end to end on the host: the fake mount
// behind its bridge (cyclops-fake-mount-bridge), **the binary `cyclops-liaison`** plugged on it by
// `--tcp`, as on the Pi's UART, the hand controller on the liaison's relay (`--relay`, through the
// proxy of shc_rig.h, which records its frames). Its code is unchanged: the product's program, with
// its delays.
//
// The effect on the mount is read by an oracle **independent of the liaison**: the bridge's USB
// port (`--usb`), the board's own `Serial`, where these tests read `:GXAS#`, the site and the date
// themselves.
//
// The oracle of the frames: for each sequence of keys, the frames expected, written by hand below,
// each with the line of the hand controller's code at efe66bd that sends it (paths under upstream/;
// LX200Client.cpp is libraries/TeenAstroLX200io/src/LX200Client.cpp, TeenAstroMountStatus.cpp
// libraries/TeenAstroMountStatus/, LX200Navigation.cpp libraries/TeenAstroLX200io/src/, the others
// TeenAstroSHC/). Between and around them the hand controller polls :GXAS# for its main page
// (SmartController_Display.cpp:440 updateAllState -> TeenAstroMountStatus.cpp:383 ->
// LX200Client.cpp:183) and in its action menu (Actions_Tel.cpp:224 updateMount): those frames are
// set aside before the comparison, and their replies checked.
//
// The tests: the startup and its identification, the main page, a move, a goto from a catalogue,
// the tracking; the HAT's free keys, the two sites of ESP.reset() (a rotation, a mute board), the
// screen's orientation, a new card's EEPROM; and what only the liaison does: the hand controller cut
// in the middle of a move, stopped by the liaison (proposition 10); and the longest wait of a frame
// behind this liaison's traffic, at the board's own speed (relay_wait_at_board_speed, [carte 17]),
// whose probe comes back after its move closed first (probe_reconnection_is_served, #159); the
// journal dead or held (#383); and a relay gone bad — one that sends without end, one whose address
// swallows the connections —, the loop going on (relay_flood, relay_black_hole, #392). The rig
// runs the board four times faster than the wall clock (--speed 4), but for relay_wait_at_board_speed
// (--speed 1).
//
// Environment: SHC, the program; BRIDGE, the bridge; LIAISON, the program cyclops-liaison.
//
//   liaison_tests [name...]     runs the named tests, or all of them; exit status 1 if one fails.

#include "shc_rig.h"

#include <TeenAstroCommandDef.h>

#include <arpa/inet.h>
#include <atomic>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <csignal>
#include <cstdio>
#include <cstring>
#include <deque>
#include <fcntl.h>
#include <fstream>
#include <functional>
#include <iterator>
#include <map>
#include <mutex>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <set>
#include <sys/socket.h>
#include <sys/un.h>
#include <thread>
#include <unistd.h>
#include <vector>

using namespace test;
using namespace shc;
using namespace std::chrono;

namespace
{

const double DEG = M_PI / 180.0;

/// The polling, set aside before the frames are compared with the oracle.
const std::vector<std::string> POLL = {":GXAS#"};

double arcmin(double ra1, double dec1, double ra2, double dec2)
{
    const double c = std::sin(dec1 * DEG) * std::sin(dec2 * DEG) +
                     std::cos(dec1 * DEG) * std::cos(dec2 * DEG) * std::cos((ra1 - ra2) * 15.0 * DEG);
    return std::acos(std::max(-1.0, std::min(1.0, c))) / DEG * 60.0;
}

std::string config(const std::string &key)
{
    for (const auto &line : runLines(env("SHC") + " --print-config"))
        if (line.compare(0, key.size() + 1, key + " ") == 0)
            return line.substr(key.size() + 1);
    return std::string();
}

int portAfter(const std::string &text, const std::string &label)
{
    const size_t at = text.find(label);
    return at == std::string::npos ? 0 : std::atoi(text.c_str() + at + label.size());
}

// --- the rig ------------------------------------------------------------------------------------

/// The fake mount behind its bridge, its hand-controller port and its USB port; the liaison on
/// the first, by TCP, its relay on a fixed port of the loopback (the same across its restarts).
class LiaisonRig
{
    public:
        explicit LiaisonRig(double speed = 4.0)
        {
            char tmpl[] = "/tmp/shc-liaison-XXXXXX";
            const char *made = mkdtemp(tmpl);
            CHECK(made != nullptr, "mkdtemp");
            m_dir = made;
            const std::string bridge = env("BRIDGE");
            CHECK(!bridge.empty(), "BRIDGE is not set");
            CHECK(!env("LIAISON").empty(), "LIAISON is not set");
            std::vector<std::string> argv = {bridge, "--shc", "127.0.0.1:0", "--usb", "127.0.0.1:0", "--speed",
                                             std::to_string(speed), "--settle", "15"
                                            };
            for (const char *frame : {":S!3#", ":St+45*00:00#", ":Sg+000*00:00#"})
            {
                argv.push_back("--setup");
                argv.push_back(frame);
            }
            m_bridge.reset(new Process(argv, m_dir + "/bridge.out", m_dir + "/bridge.err"));
            const auto deadline = steady_clock::now() + seconds(120);
            while (steady_clock::now() < deadline && m_usb == 0)
            {
                const std::string out = readFile(m_dir + "/bridge.out");
                if (out.find("ready") != std::string::npos)
                {
                    m_shc = portAfter(out, "shc 127.0.0.1:");
                    m_usb = portAfter(out, "usb 127.0.0.1:");
                }
                else
                    std::this_thread::sleep_for(milliseconds(50));
            }
            CHECK(m_shc > 0 && m_usb > 0, "the bridge did not come up: " + readFile(m_dir + "/bridge.err"));
            m_relay = freePort();
            startLiaison();
            log("liaison rig up in " + m_dir + " (bridge: shc " + std::to_string(m_shc) + ", usb " +
                std::to_string(m_usb) + "; the liaison's relay on " + std::to_string(m_relay) + ")");
        }
        ~LiaisonRig()
        {
            m_liaison.reset();
            m_bridge.reset();
        }

        /// Starts the liaison (again), and waits for its session.
        void startLiaison()
        {
            ++m_runs;
            const std::vector<std::string> argv = {env("LIAISON"), "--tcp", "127.0.0.1:" + std::to_string(m_shc),
                                                   "--socket", socket(), "--no-time-origin", "--relay",
                                                   "127.0.0.1:" + std::to_string(m_relay)
                                                  };
            m_liaison.reset(new Process(argv, m_dir + "/liaison" + std::to_string(m_runs) + ".out", journalPath()));
            CHECK(waitJournal("session_opened", seconds(60)), "the liaison did not open its session: " + journal());
            CHECK(journal().find("relay listening at 127.0.0.1:" + std::to_string(m_relay)) != std::string::npos,
                  "the relay is not listening: " + journal());
        }
        void stopLiaison()
        {
            m_liaison.reset();
        }
        int relayPort() const
        {
            return m_relay;
        }
        int usbPort() const
        {
            return m_usb;
        }
        std::string dir() const
        {
            return m_dir;
        }
        std::string socket() const
        {
            return m_dir + "/liaison.sock";
        }
        std::string journalPath() const
        {
            return m_dir + "/liaison" + std::to_string(m_runs) + ".err";
        }
        /// The liaison's journal (its stderr: every event), this run's.
        std::string journal() const
        {
            return readFile(journalPath());
        }
        /// How many times `fragment` is in this run's journal.
        int count(const std::string &fragment) const
        {
            const std::string j = journal();
            int n = 0;
            for (size_t at = j.find(fragment); at != std::string::npos; at = j.find(fragment, at + 1))
                ++n;
            return n;
        }
        bool waitCount(const std::string &fragment, int n, milliseconds timeout) const
        {
            const auto deadline = steady_clock::now() + timeout;
            while (steady_clock::now() < deadline)
            {
                if (count(fragment) >= n)
                    return true;
                std::this_thread::sleep_for(milliseconds(50));
            }
            return false;
        }
        bool waitJournal(const std::string &fragment, milliseconds timeout) const
        {
            const auto deadline = steady_clock::now() + timeout;
            while (steady_clock::now() < deadline)
            {
                if (journal().find(fragment) != std::string::npos)
                    return true;
                std::this_thread::sleep_for(milliseconds(50));
            }
            return false;
        }
        /// The bridge's process (the board).
        int boardPid() const
        {
            return m_bridge->pid();
        }

    private:
        std::string m_dir;
        int m_shc {0};
        int m_usb {0};
        int m_relay {0};
        int m_runs {0};
        std::unique_ptr<Process> m_bridge;
        std::unique_ptr<Process> m_liaison;
};

// --- the oracle: the board read on its USB port ----------------------------------------------

/// What `:GXAS#` says on the USB port (contract § 5.3).
struct Mount
{
    bool tracking {false};
    bool slewing {false};
    int gotoState {0};
    int guiding {0};
    double ra {0}, dec {0}, alt {0}, az {0};
};

double f64At(const std::vector<uint8_t> &p, size_t at)
{
    double v = 0;
    std::memcpy(&v, p.data() + at, 8);
    return v;
}

class Usb
{
    public:
        explicit Usb(int port) : m_lx(port) {}
        /// The board's reply to `frame`, up to its '#'.
        std::string ask(const std::string &frame)
        {
            return m_lx.ask(frame, true, milliseconds(500));
        }
        Mount read()
        {
            for (int attempt = 0; attempt < 5; ++attempt)
            {
                std::vector<uint8_t> p;
                if (validGxas(m_lx.ask(":GXAS#", true, milliseconds(500)), p))
                {
                    Mount m;
                    m.tracking = p[0] & 1;
                    m.slewing = p[0] & 2;
                    m.gotoState = p[100] >> 5;
                    m.guiding = p[3] >> 5;
                    m.ra = f64At(p, 12);
                    m.dec = f64At(p, 20);
                    m.alt = f64At(p, 28);
                    m.az = f64At(p, 36);
                    return m;
                }
            }
            throw Failure{"the USB port gives no valid :GXAS#"};
        }
        bool waitFor(const std::function<bool(const Mount &)> &pred, milliseconds timeout)
        {
            const auto deadline = steady_clock::now() + timeout;
            while (steady_clock::now() < deadline)
            {
                if (pred(read()))
                    return true;
                std::this_thread::sleep_for(milliseconds(100));
            }
            return false;
        }

    private:
        Lx200 m_lx;
};

// --- a client of the liaison's socket ---------------------------------------------------------

/// A client of the liaison's socket (7_Docs/contrat-socket-liaison.md): JSON lines.
class Socket
{
    public:
        explicit Socket(const std::string &path)
        {
            m_fd = ::socket(AF_UNIX, SOCK_STREAM, 0);
            struct sockaddr_un addr {};
            addr.sun_family = AF_UNIX;
            std::strncpy(addr.sun_path, path.c_str(), sizeof(addr.sun_path) - 1);
            CHECK(::connect(m_fd, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr)) == 0,
                  "cannot connect to the liaison's socket " + path);
            send(R"({"type":"hello","protocol":"2.0","peer":"test","software":"0"})");
        }
        ~Socket()
        {
            ::close(m_fd);
        }
        void send(const std::string &line)
        {
            const std::string l = line + "\n";
            CHECK(::send(m_fd, l.data(), l.size(), MSG_NOSIGNAL) == static_cast<ssize_t>(l.size()), "socket send");
        }
        void request(const std::string &action)
        {
            send(R"({"type":"request","id":)" + std::to_string(++m_id) + R"(,"action":")" + action + R"(","args":null})");
        }
        /// Reads what arrived, without waiting long; the lines kept.
        void drain()
        {
            char buf[65536];
            for (;;)
            {
                struct pollfd p {};
                p.fd = m_fd;
                p.events = POLLIN;
                if (poll(&p, 1, 20) <= 0)
                    return;
                const ssize_t n = ::recv(m_fd, buf, sizeof(buf), 0);
                if (n <= 0)
                    return;
                m_pending.append(buf, static_cast<size_t>(n));
                size_t at;
                while ((at = m_pending.find('\n')) != std::string::npos)
                {
                    m_lines.push_back(m_pending.substr(0, at));
                    m_pending.erase(0, at + 1);
                }
            }
        }
        /// The next state the liaison publishes, as its JSON line.
        std::string state()
        {
            send(R"({"type":"subscribe","states":true,"events":false})");
            const auto deadline = steady_clock::now() + seconds(5);
            while (steady_clock::now() < deadline)
            {
                m_lines.clear();
                drain();
                for (auto it = m_lines.rbegin(); it != m_lines.rend(); ++it)
                    if (it->find(R"("type":"state")") != std::string::npos)
                    {
                        send(R"({"type":"subscribe","states":false,"events":false})");
                        return *it;
                    }
            }
            throw Failure{"no state from the liaison"};
        }

    private:
        int m_fd {-1};
        unsigned m_id {0};
        std::string m_pending;
        std::vector<std::string> m_lines;
};

/// The number after `"key":` in a JSON line, after `from` if given.
double jsonNumber(const std::string &json, const std::string &key, const std::string &from = "")
{
    size_t start = from.empty() ? 0 : json.find(from);
    CHECK(start != std::string::npos, from + " not in " + json);
    const size_t at = json.find("\"" + key + "\":", start);
    CHECK(at != std::string::npos, key + " not in " + json);
    return std::atof(json.c_str() + at + key.size() + 3);
}

// --- the probe of the relay's wait --------------------------------------------------------

/// An LX200 client on the relay, as Lx200, whose patience a predicate decides: it gives a frame up
/// when `giveUp(ms waited)` says so, or after 6 s.
class Probe
{
    public:
        explicit Probe(int port)
        {
            m_fd = ::socket(AF_INET, SOCK_STREAM, 0);
            struct sockaddr_in addr {};
            addr.sin_family = AF_INET;
            addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
            addr.sin_port = htons(static_cast<uint16_t>(port));
            if (::connect(m_fd, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr)) != 0)
            {
                ::close(m_fd);
                throw Failure{"cannot connect to the relay on port " + std::to_string(port)};
            }
            int one = 1;
            setsockopt(m_fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one));
        }
        ~Probe()
        {
            ::close(m_fd);
        }
        void send(const std::string &frame)
        {
            ::send(m_fd, frame.data(), frame.size(), MSG_NOSIGNAL);
        }
        /// Sends `frame` and gathers up to '#'; empty if given up.
        std::string ask(const std::string &frame, const std::function<bool(double)> &giveUp)
        {
            send(frame);
            const auto t0 = steady_clock::now();
            std::string reply;
            for (;;)
            {
                const double waited = duration<double, std::milli>(steady_clock::now() - t0).count();
                if (waited > 6000 || giveUp(waited))
                    return std::string();
                struct pollfd p {};
                p.fd = m_fd;
                p.events = POLLIN;
                if (poll(&p, 1, 10) <= 0)
                    continue;
                char buf[512];
                const ssize_t n = ::recv(m_fd, buf, sizeof(buf), 0);
                if (n <= 0)
                    return std::string();
                reply.append(buf, static_cast<size_t>(n));
                if (reply.find('#') != std::string::npos)
                    return reply;
            }
        }

    private:
        int m_fd {-1};
};

/// The probe connected again, as a hand controller that restarts: its connection closed **first**,
/// then a new one. The relay serves one connection at a time and closes at once any second one
/// (liaison/src/relay.rs, `Refused`; that is the liaison's rule, not this test's to change): a new
/// probe connected while the old one is still open is refused whenever a pass of the relay falls
/// between the two, and a refused probe is never served again. `hold` is the time between the two
/// halves: probe_reconnection_is_served widens it to show that no window is left.
void reconnect(std::unique_ptr<Probe> &lx, int port, milliseconds hold = milliseconds(0))
{
    lx.reset();
    std::this_thread::sleep_for(hold);
    lx.reset(new Probe(port));
}

/// What the main thread asks the probe to do before its next poll, in the order given, none lost: a
/// probe held by a reply that does not come (it gives up after 6 s) does each one late, never
/// another one in its place; and the main thread can wait until each is done.
class Orders
{
    public:
        void give(int order)
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            m_orders.push_back(order);
            ++m_given;
        }
        /// The next order, or 0.
        int take()
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            if (m_orders.empty())
                return 0;
            const int order = m_orders.front();
            m_orders.pop_front();
            return order;
        }
        void done()
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            ++m_done;
            m_changed.notify_all();
        }
        /// Waits until every order given is done; false on timeout.
        bool waitDone(milliseconds timeout)
        {
            std::unique_lock<std::mutex> lock(m_mutex);
            return m_changed.wait_for(lock, timeout, [&]
            {
                return m_done == m_given;
            });
        }

    private:
        std::mutex m_mutex;
        std::condition_variable m_changed;
        std::deque<int> m_orders;
        unsigned long m_given {0};
        unsigned long m_done {0};
};

// --- the oracle of the frames -------------------------------------------------------------------

struct Expect
{
    std::string frame;
    std::string from;
    bool prefix {false};
};

void expectFrames(const std::vector<Frame> &got, const std::vector<Expect> &want, const std::string &what)
{
    const std::vector<Frame> frames = without(got, POLL);
    std::string expected;
    for (const auto &e : want)
        expected += "\n    " + e.frame + (e.prefix ? "…" : "") + "   (" + e.from + ")";
    bool ok = frames.size() == want.size();
    for (std::size_t i = 0; ok && i < want.size(); ++i)
        ok = want[i].prefix ? frames[i].text.compare(0, want[i].frame.size(), want[i].frame) == 0
             : frames[i].text == want[i].frame;
    CHECK(ok, what + ": the hand controller's frames (polling set aside):" + show(frames) + "\n  expected:" + expected);
    log("  " + what + ": " + std::to_string(frames.size()) + " frames, as the oracle says");
}

/// Every frame got the reply of its form (the upstream table, getReplyType), whole, and nothing
/// more; :GXAS#'s is a valid state packet. All but the snapshot's last frame: the hand controller
/// keeps polling while a test reads the proxy, and the last frame's reply may still be on its way
/// (#159; serial_tests' `settled`, CI run 1884).
void expectReplies(const std::vector<Frame> &snapshot, const std::string &what)
{
    const std::vector<Frame> frames(snapshot.begin(), snapshot.empty() ? snapshot.end() : snapshot.end() - 1);
    for (const auto &f : frames)
    {
        const CMDREPLY form = getReplyType(f.text.c_str());
        bool ok = true;
        if (f.text == ":GXAS#")
        {
            std::vector<uint8_t> packet;
            ok = validGxas(f.reply, packet);
        }
        else if (form == CMDR_NO)
            ok = f.reply.empty();
        else if (form == CMDR_SHORT || form == CMDR_SHORT_BOOL)
            ok = f.reply.size() == 1;
        else if (form == CMDR_LONG)
            ok = !f.reply.empty() && f.reply.find('#') == f.reply.size() - 1;
        CHECK(ok, what + ": the reply to " + f.text + " is not the reply of its form:" + show({f}));
    }
    log("  " + what + ": " + std::to_string(frames.size()) + " replies, each whole and the right one");
}

/// setup()'s frames (SmartController.cpp:8-185).
const std::vector<Expect> STARTUP = {
    {":GVP#", "SmartController.cpp:104 updateV -> TeenAstroMountStatus.cpp:201 -> LX200Client.cpp:237"},
    {":GVN#", "TeenAstroMountStatus.cpp:203 -> LX200Client.cpp:238"},
    {":GVD#", "TeenAstroMountStatus.cpp:204 -> LX200Client.cpp:239"},
    {":GVB#", "TeenAstroMountStatus.cpp:205 -> LX200Client.cpp:240"},
    {":GVb#", "TeenAstroMountStatus.cpp:206 -> LX200Client.cpp:241"},
    {":Fa#", "SmartController.cpp:129 findFocuser -> TeenAstroMountStatus.cpp:672 -> LX200Client.cpp:316 (try 1 of 3)"},
    {":Fa#", "TeenAstroMountStatus.cpp:672 (try 2: the board has no focuser and does not reply)"},
    {":Fa#", "TeenAstroMountStatus.cpp:672 (try 3)"},
};

std::string compact(const Screen &s)
{
    std::string out = s.on ? "" : "(off) ";
    out += "rotation " + std::to_string(s.rotation) + ": ";
    for (const auto &t : s.texts)
        out += (t.color == 0 ? "[*" : "[") + t.text + "]";
    return out;
}

/// The board's site and date, as its USB port gives them (:Gtf#, :Ggf#, :GXT1#): what the hand
/// controller must not change.
struct SiteAndDate
{
    std::string latitude, longitude, date;

    explicit SiteAndDate(Usb &usb) : latitude(usb.ask(":Gtf#")), longitude(usb.ask(":Ggf#")), date(usb.ask(":GXT1#")) {}
    std::string show() const
    {
        return "latitude " + latitude + ", longitude " + longitude + ", date " + date;
    }
};

/// The rig, the proxy, the hand controller on the liaison's relay, started, on its main page; its
/// EEPROM before it starts `eeprom` (empty: none, a new card's).
struct Bench
{
    explicit Bench(double speed = 4.0, const std::vector<uint8_t> &eeprom = userEeprom())
        : rig(speed), proxy(rig.relayPort()), usb(rig.usbPort()), board(usb)
    {
        shc.reset(new Shc(rig.dir(), proxy.port(), eeprom));
        CHECK(shc->waitLog("shc: setup done", seconds(60)), "the hand controller's setup did not end: " + shc->log());
        CHECK(mainPage(), "the main page did not show");
    }

    /// The main page: right ascension and declination (SmartController_Display.cpp).
    bool mainPage(milliseconds timeout = seconds(30))
    {
        Screen last;
        const bool ok = shc->waitScreen([](const Screen & s)
        {
            return s.has("RA") && s.has("Dec");
        }, timeout, &last);
        if (!ok)
            log("  screen: " + compact(last));
        return ok;
    }

    /// The frames of the hand controller's connection `id` to the proxy (1, then 2 after a restart…).
    std::vector<Frame> connection(int id)
    {
        std::vector<Frame> out;
        for (const auto &f : proxy.frames())
            if (f.connection == id)
                out.push_back(f);
        return out;
    }

    LiaisonRig rig;
    Proxy proxy;
    Usb usb;
    /// The board's site and date before the hand controller started.
    SiteAndDate board;
    std::unique_ptr<Shc> shc;
};

/// The hand controller pushed neither the date, nor the time, nor the site; the board's, read on
/// its USB port, are unchanged (its clock runs on: its date is the one it had; the time is held by
/// the frames).
void expectNoTimeNorSite(Bench &b, const std::string &what)
{
    const auto pushed = starting(b.proxy.frames(), timeAndSiteFrames());
    CHECK(pushed.empty(), what + ": the hand controller pushed the date, the time or the site:" + show(pushed));
    const SiteAndDate now(b.usb);
    CHECK(now.latitude == b.board.latitude && now.longitude == b.board.longitude,
          what + ": the board's site changed: " + b.board.show() + " -> " + now.show());
    CHECK(now.date == b.board.date, what + ": the board's date changed: " + b.board.show() + " -> " + now.show());
    log("  " + what + ": neither date, nor time, nor site pushed (" + now.show() + ")");
}

/// setup()'s frames, then its :GXAS# (SmartController.cpp:138); the board identified, no reply to
/// :Fa# (no focuser).
void expectStartup(const std::vector<Frame> &frames, const std::string &what)
{
    CHECK(frames.size() > STARTUP.size(), what + ": too few frames:" + show(frames));
    expectFrames(std::vector<Frame>(frames.begin(), frames.begin() + static_cast<long>(STARTUP.size())), STARTUP, what);
    CHECK(frames[STARTUP.size()].text == ":GXAS#", what + ": setup's :GXAS# (SmartController.cpp:138)");
    CHECK(frames[0].reply == "TeenAstro#" && frames[1].reply == "1.6.12#",
          what + ": the board identified: " + frames[0].reply + " " + frames[1].reply);
    for (std::size_t i = 5; i < 8; ++i)
        CHECK(frames[i].reply.empty(), what + ": :Fa#: no focuser, no reply");
}

// ================================================================================================

/// The startup through the liaison: the board identified, the main page, then only polling, every
/// reply whole; the liaison publishes the hand controller connected and identified; no frame of
/// the hand controller stopped or unanswered.
void startup()
{
    Bench b;
    const auto frames = b.proxy.frames();
    CHECK(frames.size() > STARTUP.size(), "too few frames:" + show(frames));
    expectFrames(std::vector<Frame>(frames.begin(), frames.begin() + static_cast<long>(STARTUP.size())), STARTUP,
                 "setup");
    CHECK(frames[0].reply == "TeenAstro#" && frames[1].reply == "1.6.12#",
          "the board identified: " + frames[0].reply + " " + frames[1].reply);
    std::this_thread::sleep_for(seconds(5));
    const auto later = b.proxy.since(STARTUP.size());
    expectFrames(later, {}, "after setup, only polling");
    expectReplies(later, "polling");
    Socket s(b.rig.socket());
    const std::string state = s.state();
    const size_t at = state.find(R"("handset":{)");
    CHECK(at != std::string::npos, "no handset in the state: " + state);
    const std::string handset = state.substr(at, state.find('}', at) - at);
    CHECK(handset.find(R"("connected":true)") != std::string::npos &&
          handset.find(R"("identified":true)") != std::string::npos,
          "the liaison publishes the hand controller connected and identified: " + handset);
    CHECK(jsonNumber(state, "stopped", "\"relay\":") == 0, "no frame stopped");
    CHECK(jsonNumber(state, "lost_replies", "\"relay\":") == 3, "the three :Fa# only, unanswered: " + state);
    CHECK(b.rig.journal().find("session_lost") == std::string::npos, "the liaison kept its session");
    for (const auto &f : starting(b.proxy.frames(), timeAndSiteFrames()))
        CHECK(false, "the hand controller pushed the date, the time or the site: " + f.text);
}

/// The joystick up (N) held, then released: the move and its stop, read on the USB port.
void manual_motion()
{
    Bench b;
    const double alt = b.usb.read().alt;
    const std::size_t from = b.proxy.count();
    b.shc->hold("up", 100);
    CHECK(b.usb.waitFor([](const Mount & m)
    {
        return m.guiding == 3;
    }, seconds(5)), "the move did not start (guiding « buttons », on the USB port)");
    std::this_thread::sleep_for(seconds(2));
    b.shc->up("up");
    CHECK(b.usb.waitFor([](const Mount & m)
    {
        return m.guiding == 0;
    }, seconds(10)), "the move did not stop");
    std::this_thread::sleep_for(seconds(1));
    expectFrames(b.proxy.since(from), {
        {":Mn#", "SmartController.cpp:603 manualMove, N pressed -> LX200Client.cpp:753"},
        {":Qn#", "SmartController.cpp:578 manualMove, N released -> LX200Client.cpp:757"},
    }, "manual motion north");
    expectReplies(b.proxy.since(from), "manual motion north");
    const double after = b.usb.read().alt;
    CHECK(after > alt + 0.05, "the mount did not move north: altitude " + std::to_string(alt) + " -> " +
          std::to_string(after));
    CHECK(b.rig.waitJournal(R"("class":"reframe")", seconds(5)), "the liaison published the release, a reframe");
}

/// Tracking started, then stopped, from the action menu (Shift + E, « Suivi »).
void tracking()
{
    Bench b;
    CHECK(!b.usb.read().tracking, "tracking is off at the start");
    std::size_t from = b.proxy.count();
    b.shc->combo("left");
    b.shc->choose("Suivi");
    CHECK(b.shc->waitText("Démarrer le Suivi", seconds(5)), "the tracking menu, tracking off");
    b.shc->choose("Démarrer le Suivi");
    CHECK(b.usb.waitFor([](const Mount & m)
    {
        return m.tracking;
    }, seconds(10)), "tracking did not start");
    CHECK(b.mainPage(), "back to the main page");
    expectFrames(b.proxy.since(from), {
        {":Te#", "Actions_Tel.cpp:373 menuTrack, « Démarrer le Suivi » -> LX200Client.cpp:733"},
    }, "start tracking");
    expectReplies(b.proxy.since(from), "start tracking");

    from = b.proxy.count();
    b.shc->combo("left");
    b.shc->choose("Suivi");
    CHECK(b.shc->waitText("Arrêter le Suivi", seconds(5)), "the tracking menu, tracking on");
    b.shc->choose("Arrêter le Suivi");
    CHECK(b.usb.waitFor([](const Mount & m)
    {
        return !m.tracking;
    }, seconds(10)), "tracking did not stop");
    CHECK(b.mainPage(), "back to the main page");
    expectFrames(b.proxy.since(from), {
        {":Td#", "Actions_Tel.cpp:340 menuTrack, « Arrêter le Suivi » -> LX200Client.cpp:733"},
    }, "stop tracking");
    expectReplies(b.proxy.since(from), "stop tracking");
}

/// A goto from a catalogue: the frames of the hand controller, the mount on the object (read on
/// the USB port), and the liaison's gesture: a target, read back.
void catalog_goto()
{
    Bench b;
    const std::size_t from = b.proxy.count();
    b.shc->combo("left");
    b.shc->choose("Goto");
    b.shc->choose("Catalogues");
    b.shc->choose("Stars");
    b.shc->choose("Bright Stars");
    CHECK(b.shc->waitScreen([](const Screen & s)
    {
        return s.has("Goto Bright Stars") && s.texts.size() > 2;
    }, seconds(10)), "the catalogue's object");
    b.shc->tap("right");
    CHECK(b.usb.waitFor([](const Mount & m)
    {
        return m.slewing || m.gotoState != 0;
    }, seconds(10)), "the goto did not start");
    CHECK(b.usb.waitFor([](const Mount & m)
    {
        return !m.slewing && m.gotoState == 0;
    }, seconds(150)), "the goto did not end");
    CHECK(b.mainPage(seconds(60)), "back to the main page");
    const auto frames = b.proxy.since(from);
    expectFrames(frames, {
        {":Gtf#", "Actions_SyncGoto.cpp:323 menuCatalogs, getLat -> TeenAstroMountStatus.cpp:816 -> LX200Client.cpp:420"},
        {":GS#", "Actions_SyncGoto.cpp:326 menuCatalogs, getLstT0 -> TeenAstroMountStatus.cpp:815 -> LX200Client.cpp:448"},
        {":GXT1#", "Actions_SyncGoto.cpp:254 SyncGotoCatLX200 -> LX200Navigation.cpp:36 getUTCDate -> LX200Client.cpp:402"},
        {":SrL", "LX200Navigation.cpp:48 syncGoto -> LX200Client.cpp:665: the object's RA at the date", true},
        {":SdL", "LX200Client.cpp:668: its declination", true},
        {":MS#", "LX200Client.cpp:679 moveToTarget -> :578, :583"},
    }, "catalogue goto");
    expectReplies(frames, "catalogue goto");
    const auto sent = without(frames, POLL);
    const double raDeg = std::atof(sent[3].text.c_str() + 4), dec = std::atof(sent[4].text.c_str() + 4);
    CHECK(sent[5].reply == "0", ":MS# accepted (0): " + sent[5].reply);
    const Mount m = b.usb.read();
    const double off = arcmin(m.ra, m.dec, raDeg / 15.0, dec);
    CHECK(off < 1.0, "the mount is " + std::to_string(off) + "' from the target the hand controller sent");
    log("  the mount reached the object, " + std::to_string(off) + "' from it (the USB port)");
    CHECK(b.rig.journal().find(R"("class":"target")") != std::string::npos &&
          b.rig.journal().find(R"("gesture":"goto_radec")") != std::string::npos,
          "the liaison published the goto as a target, read back: " + b.rig.journal());
}

/// The HAT's three keys are free: tapped, held, they send nothing and change nothing (the mount,
/// read on the USB port, neither moves nor tracks).
void free_keys()
{
    Bench b;
    const std::size_t from = b.proxy.count();
    for (const char *k : {"key1", "key2", "key3"})
    {
        b.shc->tap(k, 300);
        b.shc->hold(k, 1500);
        b.shc->up(k);
    }
    std::this_thread::sleep_for(seconds(2));
    expectFrames(b.proxy.since(from), {}, "the three keys");
    const Screen after = b.shc->screen();
    CHECK(after.has("RA") && after.has("Dec"), "still the main page: " + compact(after));
    const Mount m = b.usb.read();
    CHECK(m.guiding == 0 && !m.tracking && !m.slewing && m.gotoState == 0, "the mount does not move (the USB port)");
}

/// ESP.reset() at its first site (SmartController.cpp:370-384): a setting that asks for a restart,
/// the rotation (« Ergonomie », « Gaucher »: EEPROM_DISPLAY180, Settings_SHC.cpp:132), restarts the
/// program, and it takes effect: the screen turned (SmartController.cpp:70-73), N and S swapped
/// (TeenAstroPad.cpp:250-257: up is now S), read on the USB port; the liaison keeps its session.
void reset_rotation()
{
    Bench b;
    const std::size_t from = b.proxy.count();
    b.shc->combo("right");
    b.shc->choose("Raquette");
    b.shc->choose("Ergonomie");
    b.shc->choose("Gaucher");
    CHECK(b.shc->waitText("pour redémarrer", seconds(10)), "the hand controller asks for a key to restart");
    expectFrames(b.proxy.since(from), {}, "the setting (no frame: the hand controller's own EEPROM)");
    std::ifstream in(b.shc->eepromPath(), std::ios::binary);
    std::vector<char> eeprom((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    CHECK(eeprom.size() > 25 && static_cast<uint8_t>(eeprom[25]) == 255, "EEPROM_DISPLAY180 committed (255)");
    const int pid = b.shc->pid();
    b.shc->tapRestarting("right", 200);
    CHECK(b.shc->waitLog("shc: restart 1: ESP.reset()", seconds(10)), "the program did not restart");
    CHECK(b.shc->log().find("main unit responding: yes") != std::string::npos, "restarted with the main unit responding");
    CHECK(b.mainPage(seconds(60)), "the main page after the restart");
    CHECK(b.shc->pid() == pid && b.shc->restarts() == 1, "the same process, executed again, once");
    const Screen s = b.shc->screen();
    CHECK(s.rotation == 2, "the screen is turned (U8G2_R2): " + compact(s));
    CHECK(b.proxy.connections() == 2, "the restarted program connected again");
    expectStartup(b.connection(2), "setup after the restart");

    const double alt = b.usb.read().alt;
    const std::size_t move = b.proxy.count();
    b.shc->hold("up", 100);
    CHECK(b.usb.waitFor([](const Mount & m)
    {
        return m.guiding == 3;
    }, seconds(5)), "the move did not start (guiding « buttons », on the USB port)");
    std::this_thread::sleep_for(seconds(2));
    b.shc->up("up");
    CHECK(b.usb.waitFor([](const Mount & m)
    {
        return m.guiding == 0;
    }, seconds(10)), "the move did not stop");
    std::this_thread::sleep_for(seconds(1));
    expectFrames(b.proxy.since(move), {
        {":Ms#", "SmartController.cpp:604 manualMove: up is S once rotated (TeenAstroPad.cpp:252) -> LX200Client.cpp:754"},
        {":Qs#", "SmartController.cpp:579 -> LX200Client.cpp:758"},
    }, "the joystick up, rotated");
    const double after = b.usb.read().alt;
    CHECK(after < alt - 0.05, "the mount did not move south (up, rotated): altitude " + std::to_string(alt) + " -> " +
          std::to_string(after));
    expectNoTimeNorSite(b, "the rotation and its restart");
    CHECK(b.rig.count("session_opened") == 1 && b.rig.count("session_lost") == 0,
          "the liaison kept its session: " + b.rig.journal());
}

/// The screen reads the joystick's way (#117). On the HAT the panel is mounted 180° from the joystick
/// (the human's finding on the card); the simulated HAT shows its pixels as seen with the joystick's
/// up (GPIO 6) at the top, from the scan the program sent the SH1106 (src/hat_sim.cpp). In a menu
/// (the action menu: a selection list, its first line selected), a vertical line of the joystick
/// pressed moves the selected line — its inverted box, in the pixels — toward that line's side of
/// the HAT: up (GPIO 6) toward the top, down (GPIO 19) toward the bottom. The key that moves to the
/// next line is pressed first (the previous one from the first line would wrap to the last), then
/// the other, back to the first line. In both settings:
///   - the default (EEPROM_DISPLAY180 0): U8G2_R0; the menu by Shift + left (E); next is down (S);
///   - « Gaucher » (255): U8G2_R2, N/S and E/W swapped (TeenAstroPad.cpp:250-257), the HAT held the
///     other way up: the menu by Shift + right (E, swapped); next is up (S, swapped).
/// The scan sent to the SH1106 is the HAT's, the same in both: only U8g2's rotation follows the
/// setting.
void orientation()
{
    struct Setting
    {
        const char *name;
        uint8_t display180;
        int rotation;
        const char *menuKey;
        const char *next;
        const char *previous;
    };
    const Setting settings[] = {
        {"default", 0, 0, "left", "down", "up"},
        {"« Gaucher »", 255, 2, "right", "up", "down"},
    };
    std::string scan;
    for (const auto &setting : settings)
    {
        log("  " + std::string(setting.name));
        std::vector<uint8_t> eeprom = userEeprom();
        eeprom[25] = setting.display180; // EEPROM_DISPLAY180
        Bench b(4.0, eeprom);
        const Screen main = b.shc->screen();
        CHECK(main.rotation == setting.rotation, std::string(setting.name) + ": U8g2's rotation " +
              std::to_string(main.rotation) + ", not " + std::to_string(setting.rotation));
        CHECK(!main.sh1106.empty(), "the simulated HAT reports the panel's scan");
        CHECK(scan.empty() || main.sh1106 == scan, std::string(setting.name) + ": the panel's scan " + main.sh1106 +
              ", not the other setting's " + scan + ": the HAT's mounting does not change with the setting");
        scan = main.sh1106;
        log("    U8g2's rotation " + std::to_string(main.rotation) + ", the SH1106's scan " + main.sh1106);

        b.shc->combo(setting.menuKey);
        Screen menu;
        CHECK(b.shc->waitScreen([](const Screen & s)
        {
            return s.has("Action Télescope") && !s.selected().empty() && s.selectedRow() >= 0;
        }, seconds(10), &menu), std::string(setting.name) + ": the action menu, by Shift + " + setting.menuKey + ": " +
        compact(menu));
        const std::string first = menu.selected();
        double row = menu.selectedRow();
        log("    the menu: [" + first + "] selected, its box at row " + std::to_string(row));

        for (const char *key : {setting.next, setting.previous})
        {
            const std::string before = b.shc->screen().selected();
            b.shc->tap(key);
            Screen after;
            CHECK(b.shc->waitScreen([&](const Screen & s)
            {
                return !s.selected().empty() && s.selected() != before && s.selectedRow() >= 0;
            }, seconds(10), &after), std::string(setting.name) + ": " + key + " did not move the selection: " +
            compact(after));
            const double moved = after.selectedRow() - row;
            const bool towardTop = std::string(key) == "up";
            log("    " + std::string(key) + ": [" + after.selected() + "] selected, its box at row " +
                std::to_string(after.selectedRow()) + (moved < 0 ? " (toward the top)" : " (toward the bottom)"));
            CHECK(towardTop ? moved < 0 : moved > 0, std::string(setting.name) + ": the joystick's " + key +
                  " moved the selection toward the HAT's " + (moved < 0 ? "top" : "bottom") + " (row " +
                  std::to_string(row) + " -> " + std::to_string(after.selectedRow()) + "), away from the line pressed");
            row = after.selectedRow();
        }
        CHECK(b.shc->screen().selected() == first, std::string(setting.name) + ": back on the first line [" + first + "]");
    }
}

/// A new card (#117): no EEPROM file. The EEPROM shim gives zeros but a visible contrast
/// (shim/EEPROM.h: 255); the screen lights at it on the first start, and setup()'s own writes (T1
/// and T2 raised to 3: SmartController.cpp:81-94) commit it with them.
void fresh_eeprom()
{
    const std::vector<uint8_t> noFile;
    Bench b(4.0, noFile);
    CHECK(b.shc->log().find("no file yet, 1024 bytes of zeros but the contrast, 255") != std::string::npos,
          "the program started without an EEPROM file: " + b.shc->log());
    const Screen s = b.shc->screen();
    CHECK(s.on && s.contrast == 255 && s.lit() > 0, "the main page lit at contrast 255: " +
          std::string(s.on ? "on" : "off") + ", contrast " + std::to_string(s.contrast) + ", " +
          std::to_string(s.lit()) + " pixels lit");
    std::ifstream in(b.shc->eepromPath(), std::ios::binary);
    std::vector<char> e((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    CHECK(e.size() == 1024, "the EEPROM committed by setup(): " + std::to_string(e.size()) + " bytes");
    std::string nonZero;
    for (std::size_t k = 0; k < e.size(); ++k)
        if (e[k] != 0)
            nonZero += " [" + std::to_string(k) + "]=" + std::to_string(static_cast<uint8_t>(e[k]));
    CHECK(nonZero == " [20]=255 [21]=3 [22]=3", "the committed EEPROM: zeros but EEPROM_Contrast 255, and T1 and T2 "
          "as setup() wrote them, 3:" + nonZero);
    log("  contrast 255 on the first start; committed by setup():" + nonZero);
}

/// ESP.reset() at its second site (SmartController.cpp:385-399): the board made mute (its process
/// stopped), the hand controller declares it not connected; the board given back, the liaison opens
/// its session again, and a key: the program restarts and connects again.
///
/// On its main page the hand controller never declares a mute board: each refresh removes one
/// failure (SmartController_Display.cpp:435) and its failed :GXAS# adds one
/// (TeenAstroMountStatus.cpp:387). Frames that fail elsewhere do count: entering the action menu
/// refreshes the state again (Actions_Tel.cpp:224). The test enters and leaves it until the hand
/// controller declares the board lost, as a user would, trying.
void reset_mute()
{
    Bench b;
    const int board = b.rig.boardPid();
    CHECK(board > 0, "the bridge's process");
    kill(board, SIGSTOP);
    log("  the board is mute");
    // A key on the « not connected » message dismisses it and restarts the program at once: each
    // round waits long enough (a refresh lasts the 4 s delay) to see the message before the next.
    bool declared = false;
    for (int round = 0; round < 10 && !declared; ++round)
    {
        b.shc->combo("left");
        Screen s;
        b.shc->waitScreen([](const Screen & sc)
        {
            return sc.has("Action Télescope") || sc.has("pas Connecté");
        }, seconds(20), &s);
        declared = s.has("pas Connecté");
        if (!declared && s.has("Action Télescope"))
        {
            b.shc->tap("left");
            declared = b.shc->waitText("pas Connecté", seconds(15));
        }
        log("  round " + std::to_string(round + 1) + ": " + compact(b.shc->screen()));
    }
    CHECK(declared, "the hand controller did not declare the board lost");
    log("  the hand controller says: !! ERREUR !! pas Connecté");
    kill(board, SIGCONT);
    log("  the board answers again");
    CHECK(b.rig.waitCount("session_opened", 2, seconds(60)), "the liaison did not open its session again: " +
          b.rig.journal());
    const int pid = b.shc->pid();
    b.shc->tapRestarting("right", 300);
    CHECK(b.shc->waitLog("shc: restart 1: ESP.reset()", seconds(20)), "the program did not restart");
    CHECK(b.shc->log().find("main unit responding: no") != std::string::npos,
          "restarted because the main unit did not respond");
    CHECK(b.mainPage(seconds(60)), "the main page after the restart");
    CHECK(b.shc->pid() == pid && b.shc->restarts() == 1, "the same process, executed again, once");
    expectStartup(b.connection(2), "setup after the restart");
    expectNoTimeNorSite(b, "the mute and the restart");
}

/// Proposition 10, end to end: the hand controller dies in the middle of a move it started (the
/// joystick held); the liaison stops the axis by its stop line (`:Qn#`), read on the USB port, and
/// says it.
void handset_gone_in_a_move()
{
    Bench b;
    b.shc->hold("up", 100);
    CHECK(b.usb.waitFor([](const Mount & m)
    {
        return m.guiding == 3;
    }, seconds(5)), "the move did not start");
    b.shc.reset();
    log("  the hand controller is gone, its joystick held");
    CHECK(b.usb.waitFor([](const Mount & m)
    {
        return m.guiding == 0;
    }, seconds(10)), "the axis was not stopped");
    CHECK(b.rig.waitJournal(R"("cause":"handset_gone")", seconds(5)), "the stop line said: " + b.rig.journal());
    CHECK(b.rig.journal().find(R"("outcome":"stopped")") != std::string::npos, "stopped: " + b.rig.journal());
    CHECK(b.rig.journal().find(R"(":Q#")") == std::string::npos, "never :Q#");
    log("  stopped by the liaison: :Qn#, the guiding read back at 0");
}

/// A probe that leaves and comes back, as relay_wait_at_board_speed's does after its move
/// (reconnect), is served again: the time between the two halves of its reconnection held at
/// 300 ms, where the relay passes some sixty times. Connected before the old connection is closed
/// (the order of that test until #159), the new probe is refused at the first pass, closed, and
/// never answered: the race that failed relay_wait_at_board_speed now and then, made certain. To
/// see it red: write reconnect()'s body in the old order — `std::unique_ptr<Probe> next(new
/// Probe(port)); sleep_for(hold); lx = std::move(next);` — and run `liaison_tests
/// probe_reconnection_is_served`: « the probe connected again is not answered », the journal saying
/// `handset_refused` (trial run 2023, 2026-10-18).
void probe_reconnection_is_served()
{
    LiaisonRig rig;
    std::unique_ptr<Probe> lx(new Probe(rig.relayPort()));
    auto answered = [&]
    {
        return lx->ask(":GXAS#", [](double)
        {
            return false;
        }).size() == 137;
    };
    CHECK(answered(), "the probe is not answered: " + rig.journal());
    reconnect(lx, rig.relayPort(), milliseconds(300));
    CHECK(answered(), "the probe connected again is not answered: " + rig.journal());
    CHECK(rig.count("handset_refused") == 0, "the probe connected again was refused: " + rig.journal());
    log("  connected again, 300 ms between the two halves: served, never refused");
}

/// The longest wait a frame meets at the liaison's relay behind **this** liaison's traffic, at the
/// board's speed (--speed 1): a probe on the relay polls :GXAS# as the hand controller does,
/// without a delay of its own, while the liaison runs read operations asked on its socket, reads
/// again after relayed settings, runs its stop line after the probe left in the middle of a move
/// (proposition 10), checks the board after a relayed restart (:$!#) and opens its session again,
/// opens it again after a mute board given back, and, restarted in the middle of a move, opens its
/// first session — the probe queued at its start: the lone '#' and its 2 s, the longest wait — and
/// stops the orphan move (proposition 11). What it judges is the relay's behaviour: through every
/// phase but the board's mute, the probe's frames are answered. The longest wait it measures, and
/// the hand controller's delays it is to stay under, are logged, not judged: a wait measured on a
/// shared runner says the runner's load as much as the liaison's sequences, and the CI judges the
/// code, not the machine's speed. The liaison's own test judges that wait in virtual time, the same
/// on every machine (`liaison/tests/relay.rs`,
/// `the_wait_of_the_handsets_frames_behind_the_liaison_is_measured`); the measure at the board's
/// speed is for a real machine, off CI. The pointing's sequences, to come, will lengthen it ([carte 17]).
void relay_wait_at_board_speed()
{
    LiaisonRig rig(1.0);
    std::atomic<bool> stop {false};
    // 1: a setting before the next poll; 2: :$!#; 3: a move, then leave and come back; 4: a move;
    // 5: connected again to the liaison restarted.
    Orders orders;
    std::mutex mutex;
    std::string phase = "idle";
    std::vector<std::string> phases {phase};
    std::map<std::string, double> worst;
    std::map<std::string, int> counts, unanswered;
    std::thread probe([&]
    {
        std::unique_ptr<Probe> lx(new Probe(rig.relayPort()));
        while (!stop)
        {
            const int s = orders.take();
            if (s == 1)
                lx->send(":SXrg,n#"); // its reply comes with the next one's
            else if (s == 2)
                lx->send(":$!#");
            else if (s == 3)
            {
                lx->send(":Mn#");
                std::this_thread::sleep_for(milliseconds(200));
                reconnect(lx, rig.relayPort());
            }
            else if (s == 4)
                lx->send(":Mn#");
            else if (s == 5)
            {
                // The liaison restarted: connected again as soon as its relay listens, as the
                // hand controller retries, and asks at once.
                lx.reset();
                while (!stop && !lx)
                {
                    try
                    {
                        lx.reset(new Probe(rig.relayPort()));
                    }
                    catch (const Failure &)
                    {
                        std::this_thread::sleep_for(milliseconds(2));
                    }
                }
                if (!lx)
                    break;
            }
            if (s != 0)
                orders.done();
            const auto t0 = steady_clock::now();
            std::string reply = lx->ask(":GXAS#", [](double)
            {
                return false;
            });
            const double waited = duration<double, std::milli>(steady_clock::now() - t0).count();
            if (s == 1 && !reply.empty() && reply[0] == '1')
                reply.erase(0, 1);
            {
                std::lock_guard<std::mutex> lock(mutex);
                if (reply.size() == 137)
                {
                    worst[phase] = std::max(worst[phase], waited);
                    ++counts[phase];
                }
                else
                    ++unanswered[phase];
            }
            std::this_thread::sleep_for(milliseconds(5));
        }
    });
    auto setPhase = [&](const std::string &p)
    {
        std::lock_guard<std::mutex> lock(mutex);
        phase = p;
        phases.push_back(p);
        log("  phase: " + p);
    };
    // An order given, then done by the probe (it may be held up to 6 s by a reply that does not come).
    auto order = [&](int s)
    {
        orders.give(s);
        CHECK(orders.waitDone(seconds(15)), "the probe did not do the order " + std::to_string(s));
    };
    try
    {
        std::this_thread::sleep_for(seconds(5));
        setPhase("read operations");
        {
            Socket s(rig.socket());
            for (int i = 0; i < 10; ++i)
            {
                s.request("mount.check");
                s.request("mount.read_model");
                std::this_thread::sleep_for(milliseconds(500));
                s.drain();
            }
        }
        setPhase("settings read again");
        for (int i = 0; i < 5; ++i)
        {
            order(1);
            std::this_thread::sleep_for(seconds(1));
        }
        setPhase("a move, the probe gone: the stop line (proposition 10)");
        order(3);
        std::this_thread::sleep_for(seconds(6));
        setPhase("a restart relayed (:$!#), the session opened again");
        order(2);
        CHECK(rig.waitJournal("session_lost", seconds(30)), "the restart was not seen: " + rig.journal());
        CHECK(rig.waitCount("session_opened", 2, seconds(60)), "the session was not opened again");
        std::this_thread::sleep_for(seconds(5));
        const int board = rig.boardPid();
        setPhase("mute");
        kill(board, SIGSTOP);
        std::this_thread::sleep_for(seconds(6));
        setPhase("given back: the session opened again");
        kill(board, SIGCONT);
        CHECK(rig.waitCount("session_opened", 3, seconds(60)), "the session was not opened after the mute: " +
              rig.journal());
        std::this_thread::sleep_for(seconds(5));
        // The liaison restarted in the middle of a move the probe started: its first opening (the
        // lone '#' and its 2 s, then its readings) begins as its relay listens, and the probe,
        // connected again at once, is queued at its start — the longest wait; then the move left
        // behind is stopped (proposition 11).
        setPhase("the liaison restarted, its first opening; the orphan move stopped (proposition 11)");
        order(4);
        std::this_thread::sleep_for(seconds(1));
        rig.stopLiaison();
        orders.give(5); // done once the relay of the liaison started again listens
        rig.startLiaison();
        CHECK(orders.waitDone(seconds(15)), "the probe did not connect again to the liaison restarted");
        CHECK(rig.waitJournal("orphan_at_opening", seconds(30)), "the orphan move was not stopped: " + rig.journal());
        std::this_thread::sleep_for(seconds(5));
    }
    catch (...)
    {
        stop = true;
        probe.join();
        throw;
    }
    stop = true;
    probe.join();
    double longest = 0;
    for (const auto &kv : worst)
    {
        log("  wait, " + kv.first + ": " + std::to_string(static_cast<int>(kv.second)) + " ms at most (" +
            std::to_string(counts[kv.first]) + " frames answered, " + std::to_string(unanswered[kv.first]) +
            " unanswered: the board restarting or stopped)");
        longest = std::max(longest, kv.second);
    }
    Socket s(rig.socket());
    const std::string state = s.state();
    log("  the liaison's own measure (relay.wait.max_wait_ns, its run since its restart): " +
        std::to_string(static_cast<int>(jsonNumber(state, "max_wait_ns", "\"relay\":") / 1e6)) + " ms");
    const double timeout = std::atof(config("timeout_ms").c_str());
    const double gxas = std::atof(config("gxas_timeout_ms").c_str());
    log("  longest wait: " + std::to_string(static_cast<int>(longest)) + " ms; the hand controller's delays: " +
        std::to_string(static_cast<int>(timeout)) + " ms, :GXAS# " + std::to_string(static_cast<int>(gxas)) + " ms");
    // The measure is information (see above): the CI judges what the probe met, not how long it
    // waited. Every phase but the mute one has frames answered: the relay serves the hand controller
    // behind the liaison's own traffic, and connected again after a move, a relayed restart, a mute
    // board given back and the liaison's restart (its first opening, which the probe met queued).
    for (const std::string &p : phases)
    {
        if (p == "mute")
            continue;
        CHECK(counts[p] > 0, "no frame answered in the phase « " + p + " »: " + rig.journal());
    }
}

// --- the journal: the `logger` dead or held -----------------------------------------------------

/// A pipe, the hand controller's journal as the images give it (its output and errors to
/// BusyBox's `logger`), the test playing the `logger`.
struct JournalPipe
{
    int read {-1};
    int write {-1};

    JournalPipe()
    {
        int fds[2];
        CHECK(pipe2(fds, O_CLOEXEC) == 0, std::string("pipe2: ") + std::strerror(errno));
        read = fds[0];
        write = fds[1];
    }
    ~JournalPipe()
    {
        closeRead();
        if (write >= 0)
            ::close(write);
    }
    /// The `logger` gone: every write to the pipe now fails (EPIPE, or SIGPIPE if not ignored).
    void closeRead()
    {
        if (read >= 0)
            ::close(read);
        read = -1;
    }
    /// The pipe filled to its last byte, never read: every write to it blocks.
    void fill()
    {
        const int flags = fcntl(write, F_GETFL);
        CHECK(fcntl(write, F_SETFL, flags | O_NONBLOCK) == 0, "O_NONBLOCK");
        const std::string chunk(4096, '.');
        for (const std::size_t size : {chunk.size(), std::size_t(1)})
            while (::write(write, chunk.data(), size) > 0)
            {
            }
        CHECK(errno == EAGAIN, std::string("filling the pipe: ") + std::strerror(errno));
        CHECK(fcntl(write, F_SETFL, flags) == 0, "blocking again");
    }
    /// What the pipe gives until `fragment` has come, `timeout` at most.
    std::string readUntil(const std::string &fragment, milliseconds timeout)
    {
        std::string text;
        const auto deadline = steady_clock::now() + timeout;
        char buf[65536];
        while (text.find(fragment) == std::string::npos && steady_clock::now() < deadline)
        {
            struct pollfd p {};
            p.fd = read;
            p.events = POLLIN;
            if (poll(&p, 1, 100) <= 0)
                continue;
            const ssize_t n = ::read(read, buf, sizeof buf);
            if (n <= 0)
                break;
            text.append(buf, static_cast<std::size_t>(n));
        }
        CHECK(text.find(fragment) != std::string::npos, "the journal never said \"" + fragment + "\"");
        return text;
    }
};

/// The hand controller, its journal on `journal`, writing a line for every frame it sends
/// (CYCLOPS_SHC_TRACE: its :GXAS# polling, lines all along); `ready` runs once its control port
/// answers. It shows its main page and relays: the joystick's up held moves the mount north and
/// its release stops it, read on the USB port, the frames those of the hand controller's code;
/// all along the same process, never restarted. `done` runs then, the hand controller still
/// running.
void relaysWithItsJournal(JournalPipe &journal, const std::function<void()> &ready,
                          const std::function<void()> &done = [] {})
{
    LiaisonRig rig;
    Proxy proxy(rig.relayPort());
    Usb usb(rig.usbPort());
    Shc shc(rig.dir(), proxy.port(), journal.write, {{"CYCLOPS_SHC_TRACE", "1"}});
    const int pid = shc.pid();
    ready();
    CHECK(shc.waitScreen([](const Screen & s)
    {
        return s.has("RA") && s.has("Dec");
    }, seconds(60)), "the main page did not show");
    const std::size_t from = proxy.count();
    shc.hold("up", 100);
    CHECK(usb.waitFor([](const Mount & m)
    {
        return m.guiding == 3;
    }, seconds(5)), "the move did not start (guiding « buttons », on the USB port)");
    shc.up("up");
    CHECK(usb.waitFor([](const Mount & m)
    {
        return m.guiding == 0;
    }, seconds(10)), "the move did not stop");
    std::this_thread::sleep_for(seconds(1));
    expectFrames(proxy.since(from), {
        {":Mn#", "SmartController.cpp:603 manualMove, N pressed -> LX200Client.cpp:753"},
        {":Qn#", "SmartController.cpp:578 manualMove, N released -> LX200Client.cpp:757"},
    }, "manual motion north");
    CHECK(shc.pid() == pid && shc.restarts() == 0, "the hand controller was started again: " + shc.status());
    done();
}

/// The `logger` dead: the journal read until « setup done », then its reader closed. Every line
/// after — one per frame — fails, and the hand controller goes on relaying (#383; before it,
/// the next line killed it: SIGPIPE).
void journal_dead()
{
    JournalPipe journal;
    relaysWithItsJournal(journal, [&]
    {
        journal.readUntil("shc: setup done", seconds(60));
        journal.closeRead();
        log("  the journal's reader closed after « setup done »");
    });
}

/// The `logger` held: the pipe full before the hand controller starts, never read while it runs.
/// Its main loop does not wait for it (#383; before it, the first line held the program before
/// its setup); read again, the journal takes up its lines.
void journal_held()
{
    JournalPipe journal;
    journal.fill();
    relaysWithItsJournal(journal, [] {}, [&]
    {
        journal.readUntil("shc: setup done", seconds(10));
        log("  the journal read again: its lines come");
    });
}

/// The hand controller on its main page, then its relay gone bad by `breakIt`: its main loop goes
/// on (#392). Sampled every second: its keys read again and again — three turns of its loop seen
/// reading them (a turn lasts a frame's delay, 4 s, when the frame fails), 60 s at most: a held
/// loop reads them no more, for good; how often it reads them is not judged (the CI judges the
/// code, not the machine's speed) —, and its screen redrawn; then a key
/// is seen and acted on, in four rounds at most — Shift + left opens the action menu, or says the board lost, or, the board
/// said lost first, its key on « pas Connecté » restarts the program, as in reset_mute —; its
/// journal says `said`.
void loopGoesOn(Bench &b, const std::function<void()> &breakIt, const std::string &said)
{
    const unsigned long frameBefore = b.shc->screen().frame;
    breakIt();
    const auto start = steady_clock::now();
    unsigned long reads = b.shc->reads("up");
    int turns = 0;
    std::string samples;
    while (turns < 3 && steady_clock::now() - start < seconds(60))
    {
        std::this_thread::sleep_for(seconds(1));
        const unsigned long now = b.shc->reads("up");
        samples += " " + std::to_string(now);
        if (now != reads)
        {
            reads = now;
            ++turns;
        }
    }
    log("  keys read (up), every second:" + samples);
    CHECK(turns >= 3, "the keys read again " + std::to_string(turns) + " times in 60 s: the loop is held; log:\n" +
          b.shc->log());
    const Screen redrawn = b.shc->screen();
    CHECK(redrawn.frame > frameBefore, "the screen was not redrawn: frame " + std::to_string(frameBefore) + " then " +
          std::to_string(redrawn.frame));
    log("  screen redrawn: frame " + std::to_string(frameBefore) + " then " + std::to_string(redrawn.frame));
    // The key acted on: the action menu, or the board said lost; or, the board said lost first, the
    // program restarted by the key that dismissed « pas Connecté » (ESP.reset(), as in reset_mute).
    // A combination read once per turn of a loop that lasts a frame's delay is not always taken
    // (upstream's buttons, on a dead line as on a mute board): tried in rounds, as reset_mute does.
    const auto actedOn = [](const Screen & sc)
    {
        return sc.has("Action Télescope") || sc.has("pas Connecté");
    };
    Screen menu;
    std::string outcome;
    for (int round = 1; round <= 4 && outcome.empty(); ++round)
    {
        b.shc->combo("left");
        const auto keyed = steady_clock::now();
        while (outcome.empty() && steady_clock::now() - keyed < seconds(20))
        {
            if (b.shc->log().find("shc: restart 1: ESP.reset()") != std::string::npos)
                outcome = "the key on « pas Connecté » restarted the program";
            else if (b.shc->waitScreen(actedOn, seconds(1), &menu))
                outcome = compact(menu);
        }
        log("  Shift + left, round " + std::to_string(round) + ": " + (outcome.empty() ? compact(menu) : outcome));
    }
    CHECK(!outcome.empty(), "Shift + left not acted on in four rounds: " + compact(menu) + "; log:\n" +
          b.shc->log());
    CHECK(b.shc->waitLog(said, seconds(5)), "the journal does not say « " + said + " »:\n" + b.shc->log());
}

/// A relay that sends without end, from the main page (#392): the proxy sends `0` without end, and
/// nothing else, on every connection. The hand controller closes the connection once a frame has
/// taken more than a frame takes, and opens it again at the next frame; its loop goes on. Before
/// #392, flush() looped as long as the relay sent, and LX200Client's wait of a reply, whose delay
/// restarts at each byte, as long as no `#` came: the loop held, the keys unread, the screen frozen.
void relay_flood()
{
    Bench b;
    loopGoesOn(b, [&]
    {
        b.proxy.flood();
    }, "shc: the relay sent more than 4096 bytes for one frame");
}

/// A relay whose address swallows the connections, from the main page (#392): the proxy closes the
/// hand controller's connection and its address drops every SYN after (its listening queue full),
/// as a `--relay` host that never answers. The hand controller's attempts are given up after 3 s,
/// none holds the loop longer than 100 ms; its loop goes on. Before
/// #392, connect() waited for the kernel's SYN retries, about 2 min each attempt.
void relay_black_hole()
{
    Bench b;
    loopGoesOn(b, [&]
    {
        CHECK(b.proxy.blackHole(), "the proxy's address does not swallow connections: the test cannot hold");
    }, "(no answer within 3000 ms)");
}

} // namespace

int main(int argc, char **argv)
{
    std::signal(SIGPIPE, SIG_IGN);
    const std::vector<Test> tests =
    {
        {"startup", startup},
        {"manual_motion", manual_motion},
        {"tracking", tracking},
        {"catalog_goto", catalog_goto},
        {"free_keys", free_keys},
        {"reset_rotation", reset_rotation},
        {"orientation", orientation},
        {"fresh_eeprom", fresh_eeprom},
        {"reset_mute", reset_mute},
        {"handset_gone_in_a_move", handset_gone_in_a_move},
        {"probe_reconnection_is_served", probe_reconnection_is_served},
        {"relay_wait_at_board_speed", relay_wait_at_board_speed},
        {"journal_dead", journal_dead},
        {"journal_held", journal_held},
        {"relay_flood", relay_flood},
        {"relay_black_hole", relay_black_hole},
    };
    return runTests("liaison_tests", tests, argc, argv);
}
