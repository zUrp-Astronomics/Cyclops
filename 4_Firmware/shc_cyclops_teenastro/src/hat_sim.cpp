// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/hat_sim.cpp, the simulated HAT the tests drive
// AUTHOR: engineer
// DATE: 2026-10-16 (the pixels in the HAT's frame, the scan reported: 2026-10-17, #117)
// STATUS: active
//
// The HAT without the HAT, for the tests on a PC (--hat sim --sim-control <port>):
//   - the screen is an SH1106 fed by the very bytes the Pi's SPI would carry (the U8g2 driver's
//     commands and pages, with DC): its 132x64 RAM, column and page pointers, display on/off,
//     contrast, segment remap and COM scan. What it shows is readable: as pixels (the visible
//     128x64), and as the text drawn into the last complete frame (src/screen_text.cpp: each string
//     U8g2 drew, at its position). The pixels are seen as on the HAT held with its joystick's up
//     (GPIO 6, Waveshare's « up ») at the top, where the panel is mounted 180° from the joystick
//     (#117): U8g2's SH1106 driver as it is (0xa1, 0xc8) shows its buffer upside down there;
//     turned (0xa0, 0xc0: shim/u8g2_ext_hat.h), upright;
//   - the keys are the HAT's eight (joystick up, down, left, right, press; key1-3), each on its GPIO:
//     a released key reads HIGH only if its line was configured with the pull-up, as on the Pi
//     where the HAT has none: a missing pull-up shows as phantom presses.
// A test speaks to it over TCP on 127.0.0.1, one command per line:
//   down <key>                   press a key                                    -> ok
//   hold <key> <ms>              press it if it is not, and return once the program has read it
//                                pressed at two instants <ms> apart: the time its button saw    -> ok
//   up <key>                     release it, and return once the program has read it released past
//                                its debounce                                    -> ok
//   tap <key> <ms>               hold, then up                                  -> ok
//   reads <key>                  how many times the program has read the key -> <n>
// A key the program never reads (key1-3: no line requested) is held <ms> by the clock instead.
//   screen                       the last frame: `frame <n>`, `power on|off`, `contrast <c>`,
//                                `rotation <0|2>` (U8g2's, the hand controller's), `sh1106 <a0|a1>
//                                <c0|c8>` (the scan last sent to the panel), `text <x> <y> <colour> <string>` per string (colour
//                                0: dark on lit, the selected line of a menu), `pixels`
//                                and 64 lines of 128 `#`/`.`, then `end`
//   status                       `pid <pid> restarts <n> frames <n>`
// The control socket is closed on exec (a restart, ESP.reset()): the restarted program listens
// again on the same port.

#include "hat.h"
#include "journal.h"
#include "program.h"

#include <arpa/inet.h>
#include <atomic>
#include <cerrno>
#include <chrono>
#include <condition_variable>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <map>
#include <mutex>
#include <netinet/in.h>
#include <poll.h>
#include <sstream>
#include <sys/socket.h>
#include <thread>
#include <unistd.h>

namespace hat
{

namespace
{

using Clock = std::chrono::steady_clock;

/// How long after a release the program must still read the key before `up` returns.
constexpr int RELEASE_SETTLE_MS = 80;

const std::map<std::string, int> KEYS = {
    {"up", pin::UP},       {"down", pin::DOWN}, {"left", pin::LEFT}, {"right", pin::RIGHT},
    {"press", pin::PRESS}, {"key1", pin::KEY1}, {"key2", pin::KEY2}, {"key3", pin::KEY3},
};

/// An SH1106, as the U8g2 driver addresses it (u8x8_d_sh1106_128x64_noname: 132 columns, the
/// visible 128 from column 2).
struct Sh1106
{
    uint8_t ram[8][132] {};
    int column {0};
    int page {0};
    bool on {false};
    int contrast {0x80};
    bool remap {false};
    bool comReverse {false};
    int pendingArgument {0}; // the command whose one-byte argument comes next
    bool inverse {false};

    void command(uint8_t c)
    {
        if (pendingArgument != 0)
        {
            if (pendingArgument == 0x81)
                contrast = c;
            pendingArgument = 0;
            return;
        }
        if (c <= 0x0f)
            column = (column & 0xf0) | c;
        else if (c >= 0x10 && c <= 0x1f)
            column = (column & 0x0f) | ((c & 0x0f) << 4);
        else if (c >= 0xb0 && c <= 0xb7)
            page = c & 0x07;
        else if (c == 0xae)
            on = false;
        else if (c == 0xaf)
            on = true;
        else if (c == 0xa0 || c == 0xa1)
            remap = c == 0xa1;
        else if (c == 0xc0 || c == 0xc8)
            comReverse = c == 0xc8;
        else if (c == 0xa6 || c == 0xa7)
            inverse = c == 0xa7;
        else if (c == 0x81 || c == 0xa8 || c == 0xad || c == 0xd3 || c == 0xd5 || c == 0xd9 || c == 0xda ||
                 c == 0xdb || c == 0x8d || c == 0x20)
            // Two-byte commands (0x8d and 0x20 are the SSD1306's, in the shared init sequence).
            pendingArgument = c;
        // Else: start line (0x40-0x7f), pump voltage (0x30-0x33), entire display (0xa4/0xa5),
        // read-modify-write: no effect on what is shown here.
    }

    void data(uint8_t d)
    {
        if (column < 132)
            ram[page][column] = d;
        ++column;
    }

    /// The visible pixel (x, y), as the eye sees it on the HAT held with the joystick's up at the
    /// top (x to the right, y down). The panel shows RAM column c at the place 129 - c of its
    /// segments with the remap (0xa1), at c - 2 without (0xa0), and RAM row r at the place 63 - r
    /// of its COM lines when they are scanned reversed (0xc8), at r when not (0xc0); on the HAT, as
    /// it is mounted, the segment place is x and the COM place y. So U8g2's buffer, (x, y) at
    /// column x + 2 and row y, shows upside down with the driver's own scan (0xa1, 0xc8) and
    /// upright with the other (0xa0, 0xc0).
    bool pixel(int x, int y) const
    {
        const int c = (remap ? 127 - x : x) + 2;
        const int row = comReverse ? 63 - y : y;
        const bool bit = (ram[row / 8][c] >> (row % 8)) & 1;
        return bit != inverse;
    }
};

struct TextItem
{
    int x;
    int y;
    int color;
    std::string text;
};

class SimHat : public Backend
{
    public:
        explicit SimHat(int controlPort) : m_port(controlPort)
        {
            // The program's own count (CYCLOPS_SHC_RESTARTS, read whole and in range, a bad value
            // said and taken as 0): the sim reports the count the program logs.
            m_restarts = program::restarts();
            m_server = std::thread(&SimHat::serve, this);
            m_server.detach();
        }

        const char *name() const override
        {
            return "sim";
        }

        bool spiOpen(uint32_t, uint8_t) override
        {
            return true;
        }

        void setDc(bool high) override
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            m_dc = high;
        }

        void setReset(bool high) override
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            if (!high)
                m_screen = Sh1106();
        }

        void spiWrite(const uint8_t *bytes, std::size_t count) override
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            for (std::size_t i = 0; i < count; ++i)
            {
                if (m_dc)
                    m_screen.data(bytes[i]);
                else
                    m_screen.command(bytes[i]);
            }
        }

        void inputMode(int gpio, bool pullUp) override
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            m_keys[gpio].configured = true;
            m_keys[gpio].pullUp = pullUp;
        }

        int read(int gpio) override
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            Key &k = m_keys[gpio];
            k.lastRead = Clock::now();
            ++k.reads;
            if (k.pressed && !k.readPressed)
            {
                k.readPressed = true;
                k.firstReadPressed = k.lastRead;
            }
            m_changed.notify_all();
            if (k.pressed)
                return 0;
            return k.pullUp ? 1 : 0;
        }

        bool recordsText() const override
        {
            return true;
        }

        void frameStart() override
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            m_pending.clear();
        }

        void text(int x, int y, int color, const std::string &utf8) override
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            m_pending.push_back({x, y, color, utf8});
        }

        void frameDone(int rotation) override
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            m_shown = m_pending;
            m_rotation = rotation;
            ++m_frames;
        }

    private:
        struct Key
        {
            bool pressed {false};
            bool configured {false};
            bool pullUp {false};
            unsigned long reads {0};
            Clock::time_point lastRead {};
            Clock::time_point pressedAt {};
            bool readPressed {false};          // read pressed since the last press
            Clock::time_point firstReadPressed {};
        };

        void serve()
        {
            int fd = -1;
            for (int attempt = 0; attempt < 100 && fd < 0; ++attempt)
            {
                fd = ::socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
                int one = 1;
                setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof(one));
                struct sockaddr_in addr {};
                addr.sin_family = AF_INET;
                addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
                addr.sin_port = htons(static_cast<uint16_t>(m_port));
                if (::bind(fd, reinterpret_cast<struct sockaddr *>(&addr), sizeof(addr)) != 0 || ::listen(fd, 4) != 0)
                {
                    ::close(fd);
                    fd = -1;
                    std::this_thread::sleep_for(std::chrono::milliseconds(100));
                }
            }
            if (fd < 0)
            {
                journal::err("shc: sim: cannot listen on 127.0.0.1:%d: %s", m_port, std::strerror(errno));
                return;
            }
            journal::out("shc: sim: control on 127.0.0.1:%d", m_port);
            for (;;)
            {
                int client = ::accept4(fd, nullptr, nullptr, SOCK_CLOEXEC);
                if (client < 0)
                    continue;
                std::thread(&SimHat::session, this, client).detach();
            }
        }

        void session(int fd)
        {
            std::string buffer;
            char chunk[256];
            for (;;)
            {
                ssize_t n = ::recv(fd, chunk, sizeof(chunk), 0);
                if (n <= 0)
                    break;
                buffer.append(chunk, static_cast<std::size_t>(n));
                std::size_t eol;
                while ((eol = buffer.find('\n')) != std::string::npos)
                {
                    const std::string line = buffer.substr(0, eol);
                    buffer.erase(0, eol + 1);
                    const std::string reply = handle(line);
                    ::send(fd, reply.data(), reply.size(), MSG_NOSIGNAL);
                }
            }
            ::close(fd);
        }

        std::string handle(const std::string &line)
        {
            std::istringstream in(line);
            std::string verb, key;
            in >> verb >> key;
            if (verb == "screen")
                return screen();
            if (verb == "status")
            {
                std::lock_guard<std::mutex> lock(m_mutex);
                return "pid " + std::to_string(::getpid()) + " restarts " + std::to_string(m_restarts) + " frames " +
                       std::to_string(m_frames) + "\n";
            }
            auto it = KEYS.find(key);
            if (it == KEYS.end())
                return "error unknown key or command: " + line + "\n";
            const int gpio = it->second;
            if (verb == "down")
            {
                std::lock_guard<std::mutex> lock(m_mutex);
                press(m_keys[gpio]);
                return "ok\n";
            }
            if (verb == "up")
                return release(gpio) ? "ok\n" : "timeout: the program did not read the key\n";
            if (verb == "hold")
            {
                int ms = 0;
                in >> ms;
                return hold(gpio, ms) ? "ok\n" : "timeout: the program did not read the key\n";
            }
            if (verb == "reads")
            {
                std::lock_guard<std::mutex> lock(m_mutex);
                return std::to_string(m_keys[gpio].reads) + "\n";
            }
            if (verb == "tap")
            {
                int ms = 0;
                in >> ms;
                return tap(gpio, ms);
            }
            return "error unknown command: " + line + "\n";
        }

        void press(Key &k)
        {
            if (!k.pressed)
            {
                k.pressed = true;
                k.pressedAt = Clock::now();
                k.readPressed = false;
            }
        }

        bool hold(int gpio, int ms)
        {
            std::unique_lock<std::mutex> lock(m_mutex);
            Key &k = m_keys[gpio];
            press(k);
            if (!k.configured)
            {
                const auto until = k.pressedAt + std::chrono::milliseconds(ms);
                lock.unlock();
                std::this_thread::sleep_until(until);
                return true;
            }
            const auto limit = Clock::now() + std::chrono::seconds(30);
            return m_changed.wait_until(lock, limit, [&]
            {
                return k.readPressed && k.lastRead >= k.firstReadPressed + std::chrono::milliseconds(ms);
            });
        }

        bool release(int gpio)
        {
            std::unique_lock<std::mutex> lock(m_mutex);
            Key &k = m_keys[gpio];
            k.pressed = false;
            if (!k.configured)
                return true;
            // A read past the button's debounce (OneButton: 20 to 40 ms by the button speed,
            // TeenAstroPad.cpp:setMenuMode): its state machine has seen the release.
            const auto settled = Clock::now() + std::chrono::milliseconds(RELEASE_SETTLE_MS);
            return m_changed.wait_until(lock, settled + std::chrono::seconds(30), [&] { return k.lastRead >= settled; });
        }

        std::string tap(int gpio, int ms)
        {
            if (!hold(gpio, ms) || !release(gpio))
                return "timeout: the program did not read the key\n";
            return "ok\n";
        }

        std::string screen()
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            std::string out = "frame " + std::to_string(m_frames) + "\n";
            out += std::string("power ") + (m_screen.on ? "on" : "off") + "\n";
            out += "contrast " + std::to_string(m_screen.contrast) + "\n";
            out += "rotation " + std::to_string(m_rotation) + "\n";
            out += std::string("sh1106 ") + (m_screen.remap ? "a1" : "a0") + (m_screen.comReverse ? " c8" : " c0") + "\n";
            for (const auto &t : m_shown)
                out += "text " + std::to_string(t.x) + " " + std::to_string(t.y) + " " + std::to_string(t.color) + " " +
                       t.text + "\n";
            out += "pixels\n";
            for (int y = 0; y < 64; ++y)
            {
                std::string row(128, '.');
                for (int x = 0; x < 128; ++x)
                    if (m_screen.pixel(x, y))
                        row[x] = '#';
                out += row + "\n";
            }
            out += "end\n";
            return out;
        }

        int m_port;
        int m_restarts {0};
        std::thread m_server;
        std::mutex m_mutex;
        std::condition_variable m_changed;
        Sh1106 m_screen;
        bool m_dc {true};
        std::map<int, Key> m_keys;
        std::vector<TextItem> m_pending;
        std::vector<TextItem> m_shown;
        int m_rotation {0};
        unsigned long m_frames {0};
};

} // namespace

std::unique_ptr<Backend> makeSim(int controlPort)
{
    return std::unique_ptr<Backend>(new SimHat(controlPort));
}

} // namespace hat
