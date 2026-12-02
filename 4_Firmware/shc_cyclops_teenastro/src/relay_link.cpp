// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/relay_link.cpp, the hand controller's line to the mount: the liaison's relay
// AUTHOR: engineer
// DATE: 2026-10-16
// STATUS: active

#include "relay_link.h"
#include "journal.h"

#include <Arduino.h>

#include <arpa/inet.h>
#include <cerrno>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fcntl.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <sys/socket.h>
#include <unistd.h>

bool RelayLink::validAddress(const std::string &host)
{
    struct in_addr a {};
    return inet_pton(AF_INET, host.c_str(), &a) == 1;
}

RelayLink::RelayLink(const std::string &host, int port) : m_host(host), m_port(port)
{
    m_addr.sin_family = AF_INET;
    m_addr.sin_port = htons(static_cast<uint16_t>(port));
    inet_pton(AF_INET, host.c_str(), &m_addr.sin_addr);
}

RelayLink::~RelayLink()
{
    close();
}

bool RelayLink::connect()
{
    if (m_fd >= 0 && !m_connecting)
        return true;
    if (m_connecting)
    {
        if (finish(CONNECT_WAIT_MS))
            return true;
        if (m_fd >= 0)
        {
            if (millis() - m_attemptStart < CONNECT_GIVE_UP_MS)
                return false;
            drop();
            char why[64];
            std::snprintf(why, sizeof(why), "no answer within %lu ms", CONNECT_GIVE_UP_MS);
            down(why);
        }
    }
    if (m_attempted && millis() - m_attemptStart < RETRY_MS)
        return false;
    return start() && finish(CONNECT_WAIT_MS);
}

/// A new attempt: a non-blocking connect, under way (true) or failed at once (false, said).
bool RelayLink::start()
{
    m_attempted = true;
    m_attemptStart = millis();
    int fd = ::socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0);
    if (fd < 0)
    {
        down(std::strerror(errno));
        return false;
    }
    if (::connect(fd, reinterpret_cast<const struct sockaddr *>(&m_addr), sizeof(m_addr)) != 0 &&
            errno != EINPROGRESS)
    {
        const int e = errno;
        ::close(fd);
        down(std::strerror(e));
        return false;
    }
    m_fd = fd;
    m_connecting = true;
    return true;
}

/// Waits `waitMs` at most for the attempt under way: true once connected. A failed attempt is
/// closed and said; one still under way stays (m_connecting).
bool RelayLink::finish(int waitMs)
{
    struct pollfd p {};
    p.fd = m_fd;
    p.events = POLLOUT;
    if (poll(&p, 1, waitMs) <= 0)
        return false;
    int error = 0;
    socklen_t len = sizeof(error);
    if (getsockopt(m_fd, SOL_SOCKET, SO_ERROR, &error, &len) != 0)
        error = errno;
    if (error != 0)
    {
        drop();
        down(std::strerror(error));
        return false;
    }
    // Connected: blocking again, as write() and fill() expect it.
    const int flags = fcntl(m_fd, F_GETFL);
    if (flags < 0 || fcntl(m_fd, F_SETFL, flags & ~O_NONBLOCK) != 0)
    {
        const int e = errno;
        drop();
        down(std::strerror(e));
        return false;
    }
    int one = 1;
    setsockopt(m_fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one));
    m_connecting = false;
    m_rx.clear();
    m_rxPos = 0;
    m_frameInput = 0;
    m_frameStart = millis();
    m_saidDown = false;
    journal::out("shc: connected to the relay %s:%d", m_host.c_str(), m_port);
    return true;
}

/// Closes an attempt or a connection, without a word.
void RelayLink::drop()
{
    if (m_fd >= 0)
        ::close(m_fd);
    m_fd = -1;
    m_connecting = false;
    m_rx.clear();
    m_rxPos = 0;
}

/// An attempt failed: said once, until a connection succeeds.
void RelayLink::down(const char *why)
{
    if (m_saidDown)
        return;
    m_saidDown = true;
    journal::out("shc: the relay %s:%d does not answer (%s); retrying every %lu ms", m_host.c_str(), m_port, why,
                 RETRY_MS);
}

void RelayLink::close()
{
    if (m_fd < 0)
        return;
    const bool wasConnected = !m_connecting;
    drop();
    if (wasConnected)
        journal::out("shc: the relay connection is closed");
}

/// The relay sent more for this frame than a frame takes (more than MAX_FRAME_INPUT bytes, or
/// bytes past the frame's window): the connection is closed, said once in the program's life.
bool RelayLink::overrun()
{
    const unsigned long window = 2 * m_timeoutMs > FRAME_WINDOW_MIN_MS ? 2 * m_timeoutMs : FRAME_WINDOW_MIN_MS;
    const bool tooMuch = m_frameInput > MAX_FRAME_INPUT;
    const bool tooLong = millis() - m_frameStart > window;
    if (!tooMuch && !tooLong)
        return false;
    if (!m_saidOverrun)
    {
        m_saidOverrun = true;
        if (tooMuch)
            journal::err("shc: the relay sent more than %zu bytes for one frame: connection closed, opened again at "
                         "the next frame; said once", MAX_FRAME_INPUT);
        else
            journal::err("shc: the relay still sends %lu ms after the frame began: connection closed, opened again "
                         "at the next frame; said once", window);
    }
    close();
    return true;
}

bool RelayLink::fill(int waitMs)
{
    if (m_fd < 0 || m_connecting || overrun())
        return false;
    struct pollfd p {};
    p.fd = m_fd;
    p.events = POLLIN;
    if (poll(&p, 1, waitMs) <= 0)
        return false;
    uint8_t buf[512];
    ssize_t n = ::recv(m_fd, buf, sizeof(buf), 0);
    if (n <= 0)
    {
        if (n == 0 || (errno != EAGAIN && errno != EINTR))
        {
            journal::out("shc: the relay closed the connection");
            close();
        }
        return false;
    }
    if (m_rxPos == m_rx.size())
    {
        m_rx.clear();
        m_rxPos = 0;
    }
    m_rx.insert(m_rx.end(), buf, buf + n);
    m_frameInput += static_cast<std::size_t>(n);
    return true;
}

void RelayLink::flush()
{
    // « Flush output and discard any buffered input » (IX200Transport.h): output leaves at write.
    // A new frame: its input counted from here. What is pending is discarded, MAX_FRAME_INPUT bytes
    // at most (fill() closes past them): the loop ends.
    m_frameStart = millis();
    m_frameInput = 0;
    m_rx.clear();
    m_rxPos = 0;
    while (fill(0))
    {
        m_rx.clear();
        m_rxPos = 0;
    }
}

size_t RelayLink::write(const uint8_t *buf, size_t len)
{
    static const bool trace = std::getenv("CYCLOPS_SHC_TRACE") != nullptr;
    if (trace)
        journal::err("shc: %lu > %.*s", millis(), static_cast<int>(len), reinterpret_cast<const char *>(buf));
    if (!connect())
        return 0;
    size_t done = 0;
    while (done < len)
    {
        ssize_t n = ::send(m_fd, buf + done, len - done, MSG_NOSIGNAL);
        if (n < 0)
        {
            if (errno == EINTR)
                continue;
            close();
            return done;
        }
        done += static_cast<size_t>(n);
    }
    return done;
}

int RelayLink::available()
{
    if (m_rxPos < m_rx.size())
        return static_cast<int>(m_rx.size() - m_rxPos);
    if (m_fd < 0 || m_connecting)
    {
        delay(1);
        return 0;
    }
    if (fill(1))
        return static_cast<int>(m_rx.size() - m_rxPos);
    if (m_fd < 0)
        delay(1);
    return 0;
}

int RelayLink::read()
{
    if (m_rxPos >= m_rx.size())
        return -1;
    return m_rx[m_rxPos++];
}

void RelayLink::setTimeout(unsigned long ms)
{
    // LX200Client times its replies itself (millis()); nothing blocks here. The frame's delay
    // bounds what the relay may send for it (overrun()).
    m_timeoutMs = ms;
}
