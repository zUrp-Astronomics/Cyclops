// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/tests/shc_rig.h, what the hand controller's tests stand on
// AUTHOR: engineer
// DATE: 2026-10-16 (Shc on any line, for serial_tests: 2026-10-16, #109; the panel's scan, a missing EEPROM: 2026-10-17, #117; tapRestarting: 2026-10-18, #159)
// STATUS: active
//
// The hand controller's tests stand on the suites' harness (harness.h: the runner, the processes,
// an LX200 client), and add:
//   - Proxy, the listening point: a TCP proxy between the hand controller and the relay it is given
//     (the liaison's, liaison_tests.cpp), which records every frame the hand controller sends (time,
//     connection) and every reply; and which can turn into a broken relay: one that sends without
//     end (flood), or one whose address swallows the connections (blackHole);
//   - Shc, the hand controller itself (build/shc_cyclops_teenastro), on the simulated HAT, connected
//     to the proxy (or, for serial_tests.cpp, on the line its options name), driven over its control
//     connection: keys pressed and released, the screen read (its text and pixels), its log read.
//
// Environment: SHC, the program's path.
#pragma once

#include "harness.h"

#include <atomic>
#include <chrono>
#include <functional>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

namespace shc
{

using ms = std::chrono::milliseconds;

/// A frame the hand controller sent, as the proxy saw it.
struct Frame
{
    double t;             // ms since the proxy started
    int connection;       // 1 for the first connection of the hand controller, 2 after a restart…
    std::string text;     // the frame, from ':' to '#' (or the lone ACK byte)
    double replyAt {-1};  // ms of the first byte of its reply, -1 if none came before the next frame
    std::string reply;    // the bytes the relay sent back until the next frame
};

class Proxy
{
    public:
        explicit Proxy(int relayPort);
        ~Proxy();
        int port() const
        {
            return m_port;
        }
        std::vector<Frame> frames();
        std::size_t count();
        /// The frames from index `from` on.
        std::vector<Frame> since(std::size_t from);
        int connections();
        double now() const;
        /// From now on, the hand controller's connections, this one and the next, are sent bytes
        /// without end (`0`), and nothing else: the relay's replies are no longer passed on, so no
        /// `#` ever ends a reply.
        void flood();
        /// From now on, the proxy's address swallows connections: no more are accepted, the
        /// listening queue is set to 0 and filled, so the kernel drops every SYN that comes, and the
        /// connections open are closed. A connect() to it waits for the kernel's SYN retries, about
        /// 2 min. False if a probe connection was not held at least `hold` (the premise of the test).
        bool blackHole(std::chrono::milliseconds hold = std::chrono::milliseconds(1000));

    private:
        void acceptLoop();
        void pump(int client, int id);

        int m_relayPort;
        int m_listen {-1};
        int m_port {0};
        std::atomic<bool> m_stop {false};
        std::atomic<bool> m_flood {false};
        std::atomic<bool> m_swallow {false};
        std::vector<int> m_fillers;
        std::thread m_accept;
        std::vector<std::thread> m_pumps;
        std::mutex m_mutex;
        std::vector<Frame> m_frames;
        int m_connections {0};
        std::chrono::steady_clock::time_point m_start;
};

struct Text
{
    int x;
    int y;
    int color; // 0: dark on lit, the selected line of a menu
    std::string text;
};

struct Screen
{
    unsigned long frame {0};
    bool on {false};
    int contrast {0};
    int rotation {0};      // U8g2's, the hand controller's (2: « Gaucher »)
    std::string sh1106;    // the scan last sent to the panel: `a0 c0` (turned) or `a1 c8` (U8g2's own)
    std::vector<Text> texts;
    std::vector<std::string> pixels; // as seen on the HAT held with the joystick's up at the top

    bool has(const std::string &fragment) const;
    /// The text of the selected line of a menu (drawn dark on a lit box), or "".
    std::string selected() const;
    /// The texts, one per line, for a log.
    std::string dump() const;
    /// The lit pixels.
    int lit() const;
    /// The middle row of the selected line of a menu, in the pixels: the longest run of rows more
    /// than half lit (its inverted box), or -1.
    double selectedRow() const;
};

/// The hand controller's settings in its EEPROM before it starts, as a user would have left them:
/// screen dimming and sleep after 2550 s (EEPROM_T1, EEPROM_T2 = 255: a test outlasts the factory
/// default, 30 s), medium button speed (EEPROM_BSPEED = 1), contrast 255, not rotated, not in
/// visitor mode (TeenAstroWifi.h: the EEPROM map).
std::vector<uint8_t> userEeprom();

class Shc
{
    public:
        /// Starts the hand controller, on the simulated HAT, its line to `relayPort` (the proxy's).
        /// An empty `eeprom`: no EEPROM file, a new card's.
        Shc(const std::string &dir, int relayPort, const std::vector<uint8_t> &eeprom = userEeprom());
        /// Starts the hand controller, on the simulated HAT, with `line`, its line's options
        /// (`--serial DEVICE`, `--relay HOST:PORT`).
        Shc(const std::string &dir, const std::vector<std::string> &line, const std::vector<uint8_t> &eeprom);
        /// Starts the hand controller, on the simulated HAT, its line to `relayPort`, with the user's
        /// EEPROM, its standard output and errors both on `journal` (a descriptor of the test's: a
        /// pipe, as the images' `logger`), `environment` added to its own. log() then reads nothing.
        Shc(const std::string &dir, int relayPort, int journal, const std::map<std::string, std::string> &environment);
        ~Shc();

        Screen screen();
        void down(const std::string &key);
        /// Releases `key`; returns once the program has read it released.
        void up(const std::string &key);
        /// Presses `key` (if it is not) and returns once the program has read it pressed at two
        /// instants `ms` apart: what its button's debounce and long press measure.
        void hold(const std::string &key, int ms);
        /// Press `key`, hold it until the program has read it `holdMs` after the press, release; returns
        /// once the program has read the release, and the button's state machine has had its click
        /// delay.
        void tap(const std::string &key, int holdMs = 150);
        /// tap(), for a key whose effect is the program's restart (ESP.reset(): a key on « pour
        /// redémarrer » or on « pas Connecté »). The program may execute itself again before the sim
        /// has answered `ok`, closing the control connection: the tap is then done, and it is **not**
        /// sent again — tap() would give it to the restarted program, still in its start-up, as a key
        /// held there (#159). The test checks the restart itself, in the program's log.
        void tapRestarting(const std::string &key, int holdMs = 150);
        /// How many times the program has read `key`'s line.
        unsigned long reads(const std::string &key);
        /// Waits `atLeast`, then until the program has read `key` once more and `n` times in all.
        void waitReads(const std::string &key, unsigned long n, ms atLeast);
        /// Shift held, then `key` pressed with it, then both released: the hand controller's
        /// combinations of its main page (SmartController.cpp:427-464). Shift is held past its long
        /// press (240 ms at the medium speed, TeenAstroPad.cpp:setControlerMode), then the key past its
        /// debounce, as the program reads them, even when its main loop is slow (a mute mount: a
        /// refresh lasts a reply's delay).
        void combo(const std::string &key);
        /// Waits until the screen satisfies `pred`; the last screen read in `last`.
        bool waitScreen(const std::function<bool(const Screen &)> &pred, ms timeout, Screen *last = nullptr);
        bool waitText(const std::string &fragment, ms timeout);
        /// In a menu (UserInterfaceSelectionList): moves the cursor down to the line `label` and
        /// selects it (the joystick's right, the hand controller's W: MENU_NEXT).
        void choose(const std::string &label, int maxSteps = 12);
        std::string log();
        bool waitLog(const std::string &fragment, ms timeout);
        /// `pid <pid> restarts <n> frames <n>`, from the program.
        std::string status();
        int pid();
        int restarts();
        std::string eepromPath() const
        {
            return m_dir + "/shc-eeprom.bin";
        }
        int controlPort() const
        {
            return m_control;
        }

    private:
        void start(const std::vector<std::string> &line, const std::vector<uint8_t> &eeprom, int journal,
                   const std::map<std::string, std::string> &environment);
        std::string ask(const std::string &line, const std::string &terminator);
        /// One attempt of ask(): false if the connection was lost (the program restarted) or no reply
        /// came within 30 s.
        bool askOnce(const std::string &line, const std::string &terminator, std::string &reply);
        void reconnect();

        std::string m_dir;
        int m_control {0};
        int m_fd {-1};
        std::unique_ptr<test::Process> m_process;
};

/// Frames whose text starts with one of `prefixes`.
std::vector<Frame> starting(const std::vector<Frame> &frames, const std::vector<std::string> &prefixes);
/// Frames other than the hand controller's background polling of its main page (`poll`).
std::vector<Frame> without(const std::vector<Frame> &frames, const std::vector<std::string> &poll);
std::string show(const std::vector<Frame> &frames);

/// The frames that set the date, the time or the site (LX200Client.cpp: :SC :SL :SG :St :Sg :Se
/// :SXT0 :SXT1 :Sn :W): the hand controller must push none of them by itself.
const std::vector<std::string> &timeAndSiteFrames();

} // namespace shc
