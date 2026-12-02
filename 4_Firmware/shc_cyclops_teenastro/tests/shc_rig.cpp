// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/tests/shc_rig.cpp, what the hand controller's tests stand on
// AUTHOR: engineer
// DATE: 2026-10-16 (Shc on any line: 2026-10-16, #109; the panel's scan, the selected row, no EEPROM file: 2026-10-17, #117; tapRestarting, never a tap sent again to a restarted program: 2026-10-18, #159)
// STATUS: active

#include "shc_rig.h"

#include <algorithm>
#include <arpa/inet.h>
#include <cerrno>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <sstream>
#include <sys/socket.h>
#include <unistd.h>

namespace shc
{

using namespace std::chrono;

namespace
{

int connectTo(int port)
{
    int fd = ::socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
    struct sockaddr_in addr {};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons(static_cast<uint16_t>(port));
    if (::connect(fd, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr)) != 0)
    {
        ::close(fd);
        return -1;
    }
    int one = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one));
    return fd;
}

bool sendAll(int fd, const char *data, std::size_t n)
{
    while (n > 0)
    {
        ssize_t w = ::send(fd, data, n, MSG_NOSIGNAL);
        if (w <= 0)
        {
            if (w < 0 && errno == EINTR)
                continue;
            return false;
        }
        data += w;
        n -= static_cast<std::size_t>(w);
    }
    return true;
}

std::string printable(const std::string &s)
{
    std::string out;
    for (unsigned char c : s)
    {
        if (c >= 0x20 && c < 0x7f)
            out += static_cast<char>(c);
        else
        {
            char hex[8];
            std::snprintf(hex, sizeof(hex), "\\x%02x", c);
            out += hex;
        }
    }
    return out;
}

} // namespace

// --- Proxy ----------------------------------------------------------------------------------------

Proxy::Proxy(int relayPort) : m_relayPort(relayPort), m_start(steady_clock::now())
{
    m_listen = ::socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
    int one = 1;
    setsockopt(m_listen, SOL_SOCKET, SO_REUSEADDR, &one, sizeof(one));
    struct sockaddr_in addr {};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = 0;
    if (::bind(m_listen, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr)) != 0 || ::listen(m_listen, 4) != 0)
        throw test::Failure{"the proxy cannot listen"};
    socklen_t len = sizeof(addr);
    getsockname(m_listen, reinterpret_cast<struct sockaddr *>(&addr), &len);
    m_port = ntohs(addr.sin_port);
    m_accept = std::thread(&Proxy::acceptLoop, this);
}

Proxy::~Proxy()
{
    m_stop = true;
    if (m_accept.joinable())
        m_accept.join();
    for (auto &t : m_pumps)
        if (t.joinable())
            t.join();
    for (int fd : m_fillers)
        ::close(fd);
    ::close(m_listen);
}

void Proxy::flood()
{
    m_flood = true;
    test::log("  proxy: the relay floods the hand controller");
}

bool Proxy::blackHole(milliseconds hold)
{
    m_swallow = true;
    // The accept loop sees it at its next turn (100 ms at most) and accepts nothing more.
    std::this_thread::sleep_for(milliseconds(300));
    // A listening socket's queue length changes with listen() again. With 0, one connection
    // established and not accepted fills it (the kernel's test is « more than the backlog »), and
    // the kernel drops every SYN while it is full (tcp_conn_request: LISTENOVERFLOWS).
    ::listen(m_listen, 0);
    auto open = [this]()
    {
        int fd = ::socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0);
        struct sockaddr_in addr {};
        addr.sin_family = AF_INET;
        addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        addr.sin_port = htons(static_cast<uint16_t>(m_port));
        ::connect(fd, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr));
        m_fillers.push_back(fd);
        return fd;
    };
    struct pollfd p {};
    p.fd = open();
    p.events = POLLOUT;
    if (poll(&p, 1, 1000) <= 0)
        return false; // the filler itself was not taken
    // The probe: a connection that must stay pending, as the hand controller's will.
    p.fd = open();
    p.revents = 0;
    const bool held = poll(&p, 1, static_cast<int>(hold.count())) == 0;
    test::log(std::string("  proxy: its address swallows the connections") + (held ? "" : " (NOT: a probe got through)"));
    return held;
}

double Proxy::now() const
{
    return duration<double, std::milli>(steady_clock::now() - m_start).count();
}

void Proxy::acceptLoop()
{
    while (!m_stop)
    {
        struct pollfd p {};
        p.fd = m_listen;
        p.events = POLLIN;
        if (m_swallow)
        {
            std::this_thread::sleep_for(milliseconds(100));
            continue;
        }
        if (poll(&p, 1, 100) <= 0 || m_swallow)
            continue;
        int client = ::accept4(m_listen, nullptr, nullptr, SOCK_CLOEXEC);
        if (client < 0)
            continue;
        int one = 1;
        setsockopt(client, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one));
        int id;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            id = ++m_connections;
        }
        test::log("  proxy: the hand controller connected (connection " + std::to_string(id) + ")");
        m_pumps.emplace_back(&Proxy::pump, this, client, id);
    }
}

void Proxy::pump(int client, int id)
{
    int relay = connectTo(m_relayPort);
    if (relay < 0)
    {
        test::log("  proxy: the relay does not answer");
        ::close(client);
        return;
    }
    std::string frame;
    bool inFrame = false;
    long current = -1; // index in m_frames of this connection's last frame
    char buf[1024];
    static const std::string zeros(4096, '0');
    while (!m_stop && !m_swallow)
    {
        if (m_flood && ::send(client, zeros.data(), zeros.size(), MSG_DONTWAIT | MSG_NOSIGNAL) < 0 &&
                errno != EAGAIN && errno != EWOULDBLOCK)
            break;
        struct pollfd p[2] {};
        p[0].fd = client;
        p[0].events = POLLIN;
        p[1].fd = relay;
        p[1].events = POLLIN;
        if (poll(p, 2, m_flood ? 1 : 100) <= 0)
            continue;
        if (p[0].revents & (POLLIN | POLLHUP | POLLERR))
        {
            ssize_t n = ::recv(client, buf, sizeof(buf), 0);
            if (n <= 0)
                break;
            const double t = now();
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
                    else if (c == 0x06)
                    {
                        std::lock_guard<std::mutex> lock(m_mutex);
                        m_frames.push_back({t, id, std::string(1, c), -1, std::string()});
                        current = static_cast<long>(m_frames.size()) - 1;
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
            if (!sendAll(relay, buf, static_cast<std::size_t>(n)))
                break;
        }
        if (p[1].revents & (POLLIN | POLLHUP | POLLERR))
        {
            ssize_t n = ::recv(relay, buf, sizeof(buf), 0);
            if (n <= 0)
                break;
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
            // Flooding: the relay's replies are not passed on, nothing but `0` comes, never a `#` that
            // would end a reply.
            if (!m_flood && !sendAll(client, buf, static_cast<std::size_t>(n)))
                break;
        }
    }
    ::close(client);
    ::close(relay);
    test::log("  proxy: connection " + std::to_string(id) + " closed");
}

std::vector<Frame> Proxy::frames()
{
    std::lock_guard<std::mutex> lock(m_mutex);
    return m_frames;
}

std::size_t Proxy::count()
{
    std::lock_guard<std::mutex> lock(m_mutex);
    return m_frames.size();
}

std::vector<Frame> Proxy::since(std::size_t from)
{
    std::lock_guard<std::mutex> lock(m_mutex);
    if (from >= m_frames.size())
        return {};
    return std::vector<Frame>(m_frames.begin() + static_cast<long>(from), m_frames.end());
}

int Proxy::connections()
{
    std::lock_guard<std::mutex> lock(m_mutex);
    return m_connections;
}

// --- Screen ---------------------------------------------------------------------------------------

bool Screen::has(const std::string &fragment) const
{
    for (const auto &t : texts)
        if (t.text.find(fragment) != std::string::npos)
            return true;
    return false;
}

std::string Screen::selected() const
{
    for (const auto &t : texts)
        if (t.color == 0)
            return t.text;
    return std::string();
}

std::string Screen::dump() const
{
    std::string out = "frame " + std::to_string(frame) + (on ? " on" : " off") + " rotation " + std::to_string(rotation);
    for (const auto &t : texts)
        out += "\n    [" + std::to_string(t.x) + "," + std::to_string(t.y) + (t.color == 0 ? ",sel" : "") + "] " + t.text;
    return out;
}

int Screen::lit() const
{
    int n = 0;
    for (const auto &row : pixels)
        for (char c : row)
            n += c == '#';
    return n;
}

double Screen::selectedRow() const
{
    std::size_t bestFrom = 0, bestLength = 0, from = 0, length = 0;
    for (std::size_t y = 0; y <= pixels.size(); ++y)
    {
        const bool lit = y < pixels.size() && 2 * static_cast<std::size_t>(std::count(pixels[y].begin(), pixels[y].end(), '#')) >
                         pixels[y].size();
        if (lit)
        {
            if (length == 0)
                from = y;
            ++length;
        }
        else
        {
            if (length > bestLength)
            {
                bestFrom = from;
                bestLength = length;
            }
            length = 0;
        }
    }
    return bestLength == 0 ? -1.0 : static_cast<double>(bestFrom) + static_cast<double>(bestLength - 1) / 2.0;
}

std::vector<uint8_t> userEeprom()
{
    std::vector<uint8_t> e(1024, 0);
    e[20] = 255; // EEPROM_Contrast
    e[21] = 255; // EEPROM_T1: dimmed after 2550 s
    e[22] = 255; // EEPROM_T2: off after 2550 s
    e[23] = 1;   // EEPROM_BSPEED: medium
    e[25] = 0;   // EEPROM_DISPLAY180: not rotated
    e[26] = 0;   // EEPROM_VISITOR: off
    return e;
}

// --- Shc ------------------------------------------------------------------------------------------

Shc::Shc(const std::string &dir, int relayPort, const std::vector<uint8_t> &eeprom)
    : Shc(dir, std::vector<std::string> {"--relay", "127.0.0.1:" + std::to_string(relayPort)}, eeprom)
{
}

Shc::Shc(const std::string &dir, const std::vector<std::string> &line, const std::vector<uint8_t> &eeprom) : m_dir(dir)
{
    start(line, eeprom, -1, {});
}

Shc::Shc(const std::string &dir, int relayPort, int journal, const std::map<std::string, std::string> &environment)
    : m_dir(dir)
{
    start({"--relay", "127.0.0.1:" + std::to_string(relayPort)}, userEeprom(), journal, environment);
}

void Shc::start(const std::vector<std::string> &line, const std::vector<uint8_t> &eeprom, int journal,
                const std::map<std::string, std::string> &environment)
{
    const std::string program = test::env("SHC");
    CHECK(!program.empty(), "SHC is not set");
    if (eeprom.empty())
        std::remove(eepromPath().c_str());
    else
    {
        std::ofstream out(eepromPath(), std::ios::binary);
        out.write(reinterpret_cast<const char *>(eeprom.data()), static_cast<std::streamsize>(eeprom.size()));
    }
    m_control = test::freePort();
    std::vector<std::string> argv = {program, "--hat", "sim", "--sim-control", std::to_string(m_control)};
    argv.insert(argv.end(), line.begin(), line.end());
    argv.push_back("--eeprom");
    argv.push_back(eepromPath());
    if (journal < 0)
        m_process.reset(new test::Process(argv, m_dir + "/shc.out", m_dir + "/shc.err", environment));
    else
        m_process.reset(new test::Process(argv, journal, journal, environment));
    reconnect();
}

Shc::~Shc()
{
    if (m_fd >= 0)
        ::close(m_fd);
    m_process.reset();
}

void Shc::reconnect()
{
    if (m_fd >= 0)
        ::close(m_fd);
    m_fd = -1;
    const auto deadline = steady_clock::now() + seconds(30);
    while (steady_clock::now() < deadline)
    {
        m_fd = connectTo(m_control);
        if (m_fd >= 0)
            return;
        std::this_thread::sleep_for(milliseconds(50));
    }
    throw test::Failure{"the hand controller's control port does not answer: see " + m_dir + "/shc.out"};
}

bool Shc::askOnce(const std::string &line, const std::string &terminator, std::string &reply)
{
    reply.clear();
    const std::string out = line + "\n";
    if (m_fd < 0 || !sendAll(m_fd, out.data(), out.size()))
        return false;
    char buf[4096];
    while (reply.size() < terminator.size() ||
            reply.compare(reply.size() - terminator.size(), terminator.size(), terminator) != 0)
    {
        struct pollfd p {};
        p.fd = m_fd;
        p.events = POLLIN;
        if (poll(&p, 1, 30000) <= 0)
            return false;
        ssize_t n = ::recv(m_fd, buf, sizeof(buf), 0);
        if (n <= 0)
            return false;
        reply.append(buf, static_cast<std::size_t>(n));
    }
    return true;
}

std::string Shc::ask(const std::string &line, const std::string &terminator)
{
    for (int attempt = 0; attempt < 2; ++attempt)
    {
        std::string reply;
        if (askOnce(line, terminator, reply))
            return reply;
        // The program restarted (its control socket is closed on exec): connect again.
        reconnect();
    }
    throw test::Failure{"the hand controller does not answer `" + line + "`"};
}

Screen Shc::screen()
{
    const std::string reply = ask("screen", "\nend\n");
    Screen s;
    std::istringstream in(reply);
    std::string line;
    bool pixels = false;
    while (std::getline(in, line))
    {
        if (pixels)
        {
            if (line == "end")
                break;
            s.pixels.push_back(line);
            continue;
        }
        if (line.compare(0, 6, "frame ") == 0)
            s.frame = std::strtoul(line.c_str() + 6, nullptr, 10);
        else if (line.compare(0, 6, "power ") == 0)
            s.on = line == "power on";
        else if (line.compare(0, 9, "contrast ") == 0)
            s.contrast = std::atoi(line.c_str() + 9);
        else if (line.compare(0, 9, "rotation ") == 0)
            s.rotation = std::atoi(line.c_str() + 9);
        else if (line.compare(0, 7, "sh1106 ") == 0)
            s.sh1106 = line.substr(7);
        else if (line.compare(0, 5, "text ") == 0)
        {
            std::istringstream t(line.substr(5));
            Text item;
            t >> item.x >> item.y >> item.color;
            std::getline(t, item.text);
            if (!item.text.empty() && item.text[0] == ' ')
                item.text.erase(0, 1);
            s.texts.push_back(item);
        }
        else if (line == "pixels")
            pixels = true;
    }
    return s;
}

void Shc::down(const std::string &key)
{
    CHECK(ask("down " + key, "\n") == "ok\n", "down " + key);
}

void Shc::up(const std::string &key)
{
    CHECK(ask("up " + key, "\n") == "ok\n", "up " + key);
}

void Shc::tap(const std::string &key, int holdMs)
{
    const std::string reply = ask("tap " + key + " " + std::to_string(holdMs), "\n");
    CHECK(reply == "ok\n", "tap " + key + ": " + reply);
    // Let the button's state machine see the release and settle (click: clickMs after it).
    std::this_thread::sleep_for(milliseconds(350));
}

void Shc::tapRestarting(const std::string &key, int holdMs)
{
    std::string reply;
    if (askOnce("tap " + key + " " + std::to_string(holdMs), "\n", reply))
        CHECK(reply == "ok\n", "tap " + key + ": " + reply);
    else
        reconnect(); // the restarted program's control port; the tap is not sent again
    std::this_thread::sleep_for(milliseconds(350));
}

unsigned long Shc::reads(const std::string &key)
{
    return std::strtoul(ask("reads " + key, "\n").c_str(), nullptr, 10);
}

void Shc::waitReads(const std::string &key, unsigned long n, ms atLeast)
{
    // The program reads its keys in bursts (its main loop runs every 10 ms for 200 ms, then blocks
    // in its next refresh, up to a reply's delay): `atLeast` must pass, then a reading must come
    // after it, and `n` readings in all.
    const unsigned long from = reads(key);
    std::this_thread::sleep_for(atLeast);
    const unsigned long mark = reads(key);
    const auto deadline = steady_clock::now() + seconds(60);
    while (steady_clock::now() < deadline)
    {
        const unsigned long now = reads(key);
        if (now > mark && now >= from + n)
            return;
        std::this_thread::sleep_for(milliseconds(20));
    }
    throw test::Failure{"the hand controller does not read the key " + key};
}

void Shc::hold(const std::string &key, int ms)
{
    const std::string reply = ask("hold " + key + " " + std::to_string(ms), "\n");
    CHECK(reply == "ok\n", "hold " + key + ": " + reply);
}

void Shc::combo(const std::string &key)
{
    hold("press", 600);
    hold(key, 300);
    up(key);
    up("press");
}

bool Shc::waitScreen(const std::function<bool(const Screen &)> &pred, ms timeout, Screen *last)
{
    const auto deadline = steady_clock::now() + timeout;
    Screen s;
    do
    {
        s = screen();
        if (pred(s))
        {
            if (last != nullptr)
                *last = s;
            return true;
        }
        std::this_thread::sleep_for(milliseconds(100));
    }
    while (steady_clock::now() < deadline);
    if (last != nullptr)
        *last = s;
    return false;
}

bool Shc::waitText(const std::string &fragment, ms timeout)
{
    Screen last;
    const bool ok = waitScreen([&](const Screen & s)
    {
        return s.has(fragment);
    }, timeout, &last);
    if (!ok)
        test::log("  screen, waiting for \"" + fragment + "\": " + last.dump());
    return ok;
}

void Shc::choose(const std::string &label, int maxSteps)
{
    Screen s;
    for (int step = 0; step <= maxSteps; ++step)
    {
        // The menu is drawn: a selected line.
        CHECK(waitScreen([](const Screen & sc)
        {
            return !sc.selected().empty();
        }, seconds(10), &s), "no menu on the screen, looking for \"" + label + "\": " + s.dump());
        const std::string current = s.selected();
        if (current.find(label) != std::string::npos)
        {
            test::log("  menu: " + label);
            tap("right");
            return;
        }
        tap("down");
        waitScreen([&](const Screen & sc)
        {
            return sc.selected() != current;
        }, seconds(5), &s);
    }
    throw test::Failure{"no line \"" + label + "\" in the menu: " + s.dump()};
}

std::string Shc::log()
{
    return test::readFile(m_dir + "/shc.out") + test::readFile(m_dir + "/shc.err");
}

bool Shc::waitLog(const std::string &fragment, ms timeout)
{
    const auto deadline = steady_clock::now() + timeout;
    while (steady_clock::now() < deadline)
    {
        if (log().find(fragment) != std::string::npos)
            return true;
        std::this_thread::sleep_for(milliseconds(100));
    }
    return false;
}

std::string Shc::status()
{
    return ask("status", "\n");
}

int Shc::pid()
{
    std::istringstream in(status());
    std::string word;
    int pid = 0;
    in >> word >> pid;
    return pid;
}

int Shc::restarts()
{
    std::istringstream in(status());
    std::string w1, w2;
    int pid = 0, restarts = 0;
    in >> w1 >> pid >> w2 >> restarts;
    return restarts;
}

// --- Frames ---------------------------------------------------------------------------------------

std::vector<Frame> starting(const std::vector<Frame> &frames, const std::vector<std::string> &prefixes)
{
    std::vector<Frame> out;
    for (const auto &f : frames)
        for (const auto &p : prefixes)
            if (f.text.compare(0, p.size(), p) == 0)
            {
                out.push_back(f);
                break;
            }
    return out;
}

std::vector<Frame> without(const std::vector<Frame> &frames, const std::vector<std::string> &poll)
{
    std::vector<Frame> out;
    for (const auto &f : frames)
    {
        bool polling = false;
        for (const auto &p : poll)
            polling = polling || f.text == p;
        if (!polling)
            out.push_back(f);
    }
    return out;
}

std::string show(const std::vector<Frame> &frames)
{
    std::string out;
    for (const auto &f : frames)
    {
        char head[64];
        std::snprintf(head, sizeof(head), "\n    %9.1f c%d ", f.t, f.connection);
        out += head + printable(f.text);
        if (f.replyAt >= 0)
        {
            char lat[32];
            std::snprintf(lat, sizeof(lat), " (%.1f ms) ", f.replyAt - f.t);
            out += lat + printable(f.reply.size() > 40 ? f.reply.substr(0, 40) + "…" : f.reply);
        }
    }
    return out;
}

const std::vector<std::string> &timeAndSiteFrames()
{
    static const std::vector<std::string> prefixes = {":SC", ":SL", ":SG", ":St", ":Sg", ":Se", ":SXT0", ":SXT1",
                                                      ":Sn", ":W"
                                                     };
    return prefixes;
}

} // namespace shc
