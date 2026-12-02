// What the hand controller's suites stand on: the runner of a suite, a child process, an LX200
// client, a free port (harness.h).

#include "harness.h"

#include <arpa/inet.h>
#include <cerrno>
#include <csignal>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <fcntl.h>
#include <fstream>
#include <iostream>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <random>
#include <set>
#include <sstream>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <thread>
#include <unistd.h>

namespace test
{

using namespace std::chrono;

void log(const std::string &line)
{
    std::time_t now = std::time(nullptr);
    char stamp[16];
    std::strftime(stamp, sizeof(stamp), "%H:%M:%S", std::localtime(&now));
    std::cerr << stamp << "  " << line << std::endl;
}

/// The first line of a failure's message (where it failed, and what), 240 characters at most.
static std::string headline(const std::string &message)
{
    std::string line = message.substr(0, message.find('\n'));
    if (line.size() > 240)
        line = line.substr(0, 240) + " [...]";
    return line;
}

int runTests(const std::string &suite, const std::vector<Test> &tests, int argc, char **argv)
{
    std::set<std::string> wanted(argv + 1, argv + argc);
    struct Failed
    {
        std::string name;
        long seconds;
        std::string headline;
    };
    std::vector<Failed> failed;
    int ran = 0;
    for (const auto &t : tests)
    {
        if (!wanted.empty() && wanted.count(t.name) == 0)
            continue;
        ++ran;
        log("RUN  " + std::string(t.name));
        const auto start = steady_clock::now();
        bool ok = true;
        std::string message;
        try
        {
            t.run();
        }
        catch (const Failure &f)
        {
            ok = false;
            message = f.message;
        }
        catch (const std::exception &e)
        {
            ok = false;
            message = std::string("exception ") + e.what();
        }
        const long seconds = static_cast<long>(duration_cast<std::chrono::seconds>(steady_clock::now() - start).count());
        const std::string took = " (" + std::to_string(seconds) + " s)";
        if (ok)
        {
            log("PASS " + std::string(t.name) + took);
            continue;
        }
        failed.push_back({t.name, seconds, headline(message)});
        log("FAIL " + std::string(t.name) + took + ": " + failed.back().headline);
        log("---- " + suite + " " + t.name + ": the whole message ----");
        std::cerr << message << std::endl;
        log("---- " + suite + " " + t.name + ": end of the message ----");
    }
    for (const auto &w : wanted)
    {
        bool known = false;
        for (const auto &t : tests)
            known = known || w == t.name;
        if (!known)
            log(suite + ": no test named " + w);
    }
    log(suite + ": " + std::to_string(ran - static_cast<int>(failed.size())) + " passed, " +
        std::to_string(failed.size()) + " failed, of " + std::to_string(ran));
    for (const auto &f : failed)
        log("FAILED " + suite + " " + f.name + " (" + std::to_string(f.seconds) + " s): " + f.headline);
    return failed.empty() && ran > 0 ? 0 : 1;
}

std::string env(const char *name, const std::string &fallback)
{
    const char *v = std::getenv(name);
    return v == nullptr || *v == '\0' ? fallback : std::string(v);
}

std::string readFile(const std::string &path)
{
    std::ifstream in(path);
    std::stringstream ss;
    ss << in.rdbuf();
    return ss.str();
}

std::vector<std::string> runLines(const std::string &command)
{
    std::vector<std::string> lines;
    FILE *p = popen(command.c_str(), "r");
    if (p == nullptr)
        return lines;
    char buf[1024];
    while (std::fgets(buf, sizeof(buf), p) != nullptr)
    {
        std::string line(buf);
        while (!line.empty() && (line.back() == '\n' || line.back() == '\r'))
            line.pop_back();
        lines.push_back(line);
    }
    pclose(p);
    return lines;
}

/// Binds a TCP socket of the loopback to `port` (0: one the kernel chooses), without SO_REUSEADDR,
/// and closes it; the port bound, or 0.
static int tryBind(int port)
{
    int fd = ::socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0)
        return 0;
    struct sockaddr_in addr {};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons(static_cast<uint16_t>(port));
    int bound = 0;
    if (::bind(fd, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr)) == 0)
    {
        socklen_t len = sizeof(addr);
        if (getsockname(fd, reinterpret_cast<struct sockaddr *>(&addr), &len) == 0)
            bound = ntohs(addr.sin_port);
    }
    ::close(fd);
    return bound;
}

int freePort()
{
    // The port is free when it is returned, and taken by the program it is meant for a moment
    // later: in between, anyone may take it. A port bound to 0 comes from the kernel's ephemeral
    // range, the one every outgoing connection of every process takes its local port from — the
    // suites open hundreds, and more of them when they run side by side (ci/shc.sh). So the
    // port is drawn below that range, where only a bind by its number takes a port, among some
    // twenty thousand: only another draw of the same number in the same moment can take it.
    int low = 32768;
    {
        std::ifstream range("/proc/sys/net/ipv4/ip_local_port_range");
        int first = 0;
        if (range >> first && first > 0)
            low = first;
    }
    const int base = 10000;
    if (low > base + 1000)
    {
        static std::mt19937 draw(static_cast<unsigned>(std::random_device {}()) ^
                                 static_cast<unsigned>(getpid()) ^
                                 static_cast<unsigned>(steady_clock::now().time_since_epoch().count()));
        std::uniform_int_distribution<int> port(base, low - 1);
        for (int attempt = 0; attempt < 200; ++attempt)
        {
            const int p = tryBind(port(draw));
            if (p > 0)
                return p;
        }
    }
    // No room below the ephemeral range: one the kernel chooses, as before #159.
    return tryBind(0);
}

// --- Process ------------------------------------------------------------------------------------

Process::Process(const std::vector<std::string> &argv, const std::string &out, const std::string &err,
                 const std::map<std::string, std::string> &environment)
{
    const int o = open(out.c_str(), O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0644);
    const int e = open(err.c_str(), O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0644);
    spawn(argv, o, e, environment);
    close(o);
    close(e);
}

Process::Process(const std::vector<std::string> &argv, int out, int err,
                 const std::map<std::string, std::string> &environment)
{
    spawn(argv, out, err, environment);
}

void Process::spawn(const std::vector<std::string> &argv, int out, int err,
                    const std::map<std::string, std::string> &environment)
{
    m_pid = fork();
    if (m_pid == 0)
    {
        setpgid(0, 0);
        // SIGPIPE as a program finds it on the images: its default. The runner ignores it, and an
        // ignored signal stays ignored across exec: a program that dies of it would not, here.
        std::signal(SIGPIPE, SIG_DFL);
        int in = open("/dev/null", O_RDONLY);
        dup2(in, 0);
        dup2(out, 1);
        dup2(err, 2);
        for (const auto &kv : environment)
            setenv(kv.first.c_str(), kv.second.c_str(), 1);
        std::vector<char *> args;
        for (const auto &a : argv)
            args.push_back(const_cast<char *>(a.c_str()));
        args.push_back(nullptr);
        execvp(args[0], args.data());
        std::perror(args[0]);
        _exit(127);
    }
    if (m_pid > 0)
        setpgid(m_pid, m_pid);
}

Process::~Process()
{
    if (m_pid <= 0)
        return;
    kill(-m_pid, SIGTERM);
    for (int i = 0; i < 40; ++i)
    {
        int status = 0;
        if (waitpid(m_pid, &status, WNOHANG) == m_pid)
        {
            kill(-m_pid, SIGKILL);
            return;
        }
        std::this_thread::sleep_for(milliseconds(50));
    }
    kill(-m_pid, SIGKILL);
    waitpid(m_pid, nullptr, 0);
}

// --- Lx200 --------------------------------------------------------------------------------------

Lx200::Lx200(int port)
{
    m_fd = ::socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in addr {};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons(static_cast<uint16_t>(port));
    if (::connect(m_fd, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr)) != 0)
        throw Failure{"cannot connect to the relay on port " + std::to_string(port)};
    int one = 1;
    setsockopt(m_fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one));
}

Lx200::~Lx200()
{
    if (m_fd >= 0)
        ::close(m_fd);
}

std::string Lx200::ask(const std::string &frame, bool untilHash, milliseconds quiet)
{
    if (::send(m_fd, frame.data(), frame.size(), MSG_NOSIGNAL) != static_cast<ssize_t>(frame.size()))
        throw Failure{"relay connection lost"};
    std::string reply;
    for (;;)
    {
        struct pollfd p {};
        p.fd = m_fd;
        p.events = POLLIN;
        if (poll(&p, 1, static_cast<int>(quiet.count())) <= 0)
            break;
        char buf[512];
        ssize_t n = ::recv(m_fd, buf, sizeof(buf), 0);
        if (n <= 0)
            break;
        reply.append(buf, static_cast<size_t>(n));
        if (untilHash && reply.find('#') != std::string::npos)
            break;
    }
    return reply;
}

bool validGxas(const std::string &reply, std::vector<uint8_t> &packet)
{
    if (reply.size() != 137 || reply.back() != '#')
        return false;
    static const std::string alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    packet.clear();
    for (size_t i = 0; i < 136; i += 4)
    {
        uint32_t v = 0;
        for (size_t j = 0; j < 4; ++j)
        {
            const size_t k = alphabet.find(reply[i + j]);
            if (k == std::string::npos)
                return false;
            v = (v << 6) | static_cast<uint32_t>(k);
        }
        packet.push_back(static_cast<uint8_t>(v >> 16));
        packet.push_back(static_cast<uint8_t>(v >> 8));
        packet.push_back(static_cast<uint8_t>(v));
    }
    uint8_t x = 0;
    for (size_t i = 0; i < 101; ++i)
        x ^= packet[i];
    return packet.size() == 102 && x == packet[101];
}

} // namespace test
