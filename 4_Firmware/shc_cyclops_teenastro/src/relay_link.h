// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/relay_link.h, the hand controller's line to the mount: the liaison's relay
// AUTHOR: engineer
// DATE: 2026-10-16 (a Line, beside the serial one: 2026-10-16, #109)
// STATUS: active
//
// On TeenAstro's board the hand controller's LX200Client speaks on its serial line (`Ser`). Here it
// speaks to the liaison's LX200 relay, a TCP server on 127.0.0.1 (port 4031 by default:
// 4_Firmware/liaison/README.md), the liaison alone holding the wire to the board. This is the
// IX200Transport LX200Client takes when built with TEENASTRO_NATIVE_BUILD (IX200Transport.h).
//   - TCP_NODELAY: a frame leaves at once (Nagle would hold a frame up to 40 ms behind the delayed
//     acknowledgement of one without reply).
//   - The relay's address is an IPv4 address, never a name (validAddress): no resolver, so no DNS
//     to wait for. The liaison's relay listens on the loopback only (liaison/src/relay.rs).
//   - The connection is (re)opened on demand, at the next write, an attempt at most every RETRY_MS;
//     while it is closed, writes fail and no byte comes, so LX200Client's delays expire and the hand
//     controller counts its failures as on a dead line (TeenAstroMountStatus: four make it reset).
//   - The connection is never waited for longer than CONNECT_WAIT_MS by a write: the attempt goes on
//     in the kernel, the next writes see whether it succeeded, and it is given up CONNECT_GIVE_UP_MS
//     after it started. A relay that never answers (its SYN lost) holds the loop no longer than a
//     relay that refuses.
//   - What the relay sends for one frame is bounded (from flush(), which LX200Client calls before
//     each frame): MAX_FRAME_INPUT bytes, and nothing past twice the frame's delay (setTimeout();
//     FRAME_WINDOW_MIN_MS at least). A relay that sends more, or longer, is broken: the
//     connection is closed, said once, and opened again at the next write. Neither flush() nor
//     LX200Client's own loops on available() (flushInput(), the wait of a reply, whose delay
//     restarts at each byte) can then be held by a relay that keeps sending.
//   - available() waits up to 1 ms for a byte instead of returning at once: LX200Client polls it in a
//     loop until its delay expires (LX200Client.cpp:85-133), which would otherwise spin a core.
//   - The socket is close-on-exec: a restart (ESP.reset()) leaves no connection behind.
//   - CYCLOPS_SHC_TRACE set in the environment: every frame written is logged on stderr.
#pragma once

#include "line.h"

#include <cstddef>
#include <cstdint>
#include <netinet/in.h>
#include <string>
#include <vector>

class RelayLink : public Line
{
    public:
        /// The least time between the starts of two connection attempts while the relay is away.
        static constexpr unsigned long RETRY_MS = 500;
        /// The longest a write waits for a connection under way.
        static constexpr int CONNECT_WAIT_MS = 100;
        /// An attempt not answered after this long is given up (the kernel's first two SYN
        /// retransmissions, at 1 s and 3 s, fall within it).
        static constexpr unsigned long CONNECT_GIVE_UP_MS = 3000;
        /// The most bytes taken from the relay for one frame: 30 times a :GXAS# reply (137 bytes),
        /// the longest the hand controller asks.
        static constexpr std::size_t MAX_FRAME_INPUT = 4096;
        /// The frame's window, twice its delay, never shorter than this.
        static constexpr unsigned long FRAME_WINDOW_MIN_MS = 1000;

        /// `host`, an IPv4 address in dotted form: whether RelayLink takes it.
        static bool validAddress(const std::string &host);

        /// `host` passed validAddress(); `port` is 1 to 65535.
        RelayLink(const std::string &host, int port);
        ~RelayLink() override;

        void flush() override;
        size_t write(const uint8_t *buf, size_t len) override;
        int available() override;
        int read() override;
        void setTimeout(unsigned long ms) override;

        /// Closes the connection (Serial.end(): the mount-type menu, before its reset).
        void close() override;
        bool connected() const
        {
            return m_fd >= 0 && !m_connecting;
        }

    private:
        bool connect();
        bool start();
        bool finish(int waitMs);
        void drop();
        void down(const char *why);
        bool fill(int waitMs);
        bool overrun();

        std::string m_host;
        int m_port;
        struct sockaddr_in m_addr {};
        int m_fd {-1};
        bool m_connecting {false};
        unsigned long m_attemptStart {0};
        bool m_attempted {false};
        bool m_saidDown {false};
        unsigned long m_timeoutMs {0};
        unsigned long m_frameStart {0};
        std::size_t m_frameInput {0};
        bool m_saidOverrun {false};
        std::vector<uint8_t> m_rx;
        std::size_t m_rxPos {0};
};
