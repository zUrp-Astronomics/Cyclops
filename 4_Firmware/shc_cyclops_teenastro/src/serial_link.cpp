// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/serial_link.cpp, the hand controller's line to the mount: the Pi's UART
// AUTHOR: engineer
// DATE: 2026-10-16 (#109)
// STATUS: active

#include "serial_link.h"
#include "journal.h"

#include <Arduino.h>

#include <cerrno>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fcntl.h>
#include <poll.h>
#include <termios.h>
#include <unistd.h>

namespace
{
/// The least time between two attempts to open the device while it cannot be.
constexpr unsigned long RETRY_MS = 500;
/// How long a write may wait for room in the kernel's buffer (a frame is a few bytes: never, in
/// practice) before the line is taken for lost.
constexpr int WRITE_WAIT_MS = 1000;

bool speedOf(int baud, speed_t &speed)
{
    switch (baud)
    {
        case 9600:
            speed = B9600;
            return true;
        case 19200:
            speed = B19200;
            return true;
        case 38400:
            speed = B38400;
            return true;
        case 57600:
            speed = B57600;
            return true;
        case 115200:
            speed = B115200;
            return true;
        default:
            return false;
    }
}
} // namespace

SerialLink::SerialLink(const std::string &device, int baud) : m_device(device), m_baud(baud) {}

SerialLink::~SerialLink()
{
    close();
}

bool SerialLink::open()
{
    if (m_fd >= 0)
        return true;
    const unsigned long now = millis();
    if (m_lastAttempt != 0 && now - m_lastAttempt < RETRY_MS)
        return false;
    m_lastAttempt = now == 0 ? 1 : now;

    auto refuse = [this](const char *what, int err)
    {
        if (!m_saidDown)
        {
            m_saidDown = true;
            journal::out("shc: the line %s: %s: %s; retrying every %lu ms", m_device.c_str(), what,
                         std::strerror(err), RETRY_MS);
        }
        return false;
    };

    speed_t speed;
    if (!speedOf(m_baud, speed))
        return refuse("no such rate", EINVAL);
    int fd = ::open(m_device.c_str(), O_RDWR | O_NOCTTY | O_NONBLOCK | O_CLOEXEC);
    if (fd < 0)
        return refuse("cannot be opened", errno);
    int err = 0;
    const char *step = nullptr;
    struct termios tio {};
    auto failed = [&](const char *what)
    {
        step = what;
        err = errno;
    };
    if (tcgetattr(fd, &tio) != 0)
        failed("is not a terminal (tcgetattr)");
    if (step == nullptr)
    {
        cfmakeraw(&tio);
        tio.c_cflag &= ~(CSIZE | PARENB | CSTOPB | CRTSCTS | HUPCL);
        tio.c_cflag |= CS8 | CREAD | CLOCAL;
        tio.c_iflag &= ~(IXON | IXOFF | IXANY);
        tio.c_cc[VMIN] = 0;
        tio.c_cc[VTIME] = 0;
        cfsetispeed(&tio, speed);
        cfsetospeed(&tio, speed);
        if (tcsetattr(fd, TCSANOW, &tio) != 0)
            failed("cannot be configured (tcsetattr)");
    }
    if (step == nullptr)
    {
        // Read back: tcsetattr succeeds when any of the changes was made.
        struct termios got {};
        if (tcgetattr(fd, &got) != 0 || cfgetospeed(&got) != speed || cfgetispeed(&got) != speed ||
                (got.c_lflag & (ICANON | ECHO | ISIG)) != 0 || (got.c_oflag & OPOST) != 0 ||
                (got.c_cflag & CSIZE) != CS8 || (got.c_cflag & (PARENB | CSTOPB | CRTSCTS)) != 0)
        {
            step = "did not take 8N1 raw at the rate asked";
            err = EINVAL;
        }
    }
    if (step != nullptr)
    {
        ::close(fd);
        return refuse(step, err);
    }
    tcflush(fd, TCIOFLUSH);
    m_fd = fd;
    m_rx.clear();
    m_rxPos = 0;
    m_saidDown = false;
    journal::out("shc: the line %s is open: %d bauds, 8N1, raw, no flow control", m_device.c_str(), m_baud);
    return true;
}

void SerialLink::close()
{
    if (m_fd < 0)
        return;
    ::close(m_fd);
    m_fd = -1;
    m_rx.clear();
    m_rxPos = 0;
    journal::out("shc: the line %s is closed", m_device.c_str());
}

void SerialLink::lost(const char *what, int err)
{
    journal::out("shc: the line %s: %s: %s; closed, opened again at the next frame", m_device.c_str(), what,
                 std::strerror(err));
    close();
}

bool SerialLink::fill(int waitMs)
{
    if (m_fd < 0)
        return false;
    struct pollfd p {};
    p.fd = m_fd;
    p.events = POLLIN;
    const int r = poll(&p, 1, waitMs);
    if (r <= 0)
        return false;
    if ((p.revents & POLLIN) == 0)
    {
        // POLLHUP, POLLERR, POLLNVAL: the device is gone (a USB adapter unplugged, a pty's master closed).
        lost("hung up", EIO);
        return false;
    }
    uint8_t buf[512];
    const ssize_t n = ::read(m_fd, buf, sizeof(buf));
    if (n <= 0)
    {
        if (n < 0 && (errno == EAGAIN || errno == EINTR))
            return false;
        lost("read", n == 0 ? EIO : errno);
        return false;
    }
    if (m_rxPos == m_rx.size())
    {
        m_rx.clear();
        m_rxPos = 0;
    }
    m_rx.insert(m_rx.end(), buf, buf + n);
    return true;
}

void SerialLink::flush()
{
    m_rx.clear();
    m_rxPos = 0;
    if (m_fd < 0)
        return;
    tcdrain(m_fd);
    tcflush(m_fd, TCIFLUSH);
}

size_t SerialLink::write(const uint8_t *buf, size_t len)
{
    static const bool trace = std::getenv("CYCLOPS_SHC_TRACE") != nullptr;
    if (trace)
        journal::err("shc: %lu > %.*s", millis(), static_cast<int>(len), reinterpret_cast<const char *>(buf));
    if (!open())
        return 0;
    size_t done = 0;
    while (done < len)
    {
        const ssize_t n = ::write(m_fd, buf + done, len - done);
        if (n < 0)
        {
            if (errno == EINTR)
                continue;
            if (errno == EAGAIN)
            {
                struct pollfd p {};
                p.fd = m_fd;
                p.events = POLLOUT;
                if (poll(&p, 1, WRITE_WAIT_MS) > 0 && (p.revents & POLLOUT) != 0)
                    continue;
                lost("write: no room in the output buffer", EAGAIN);
                return done;
            }
            lost("write", errno);
            return done;
        }
        done += static_cast<size_t>(n);
    }
    return done;
}

int SerialLink::available()
{
    if (m_rxPos < m_rx.size())
        return static_cast<int>(m_rx.size() - m_rxPos);
    if (m_fd < 0)
    {
        delay(1);
        return 0;
    }
    if (fill(1))
        return static_cast<int>(m_rx.size() - m_rxPos);
    return 0;
}

int SerialLink::read()
{
    if (m_rxPos >= m_rx.size())
        return -1;
    return m_rx[m_rxPos++];
}

void SerialLink::setTimeout(unsigned long)
{
    // LX200Client times its replies itself (millis()); nothing blocks here.
}
