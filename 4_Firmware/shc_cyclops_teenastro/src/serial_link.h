// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/serial_link.h, the hand controller's line to the mount: the Pi's UART
// AUTHOR: engineer
// DATE: 2026-10-16 (#109)
// STATUS: active
//
// The hand controller straight on the board's hand-controller port, as on its own board: a serial
// device (on the Pi, the PL011 on GPIO 14/15, /dev/ttyAMA0), at the rate the .ino passes to
// Ser.begin() (57 600, SmartConfig.h's SERIAL_BAUD), 8 data bits, no parity, one stop bit, no flow
// control (SmartController.cpp:18-20: SERIAL_8N1 on the ESP32, the default on the ESP8266). Cyclops's
// code: upstream's own serial transport is StreamTransport (an Arduino Stream), which this build
// does not compile.
//   - Raw: no echo, no line discipline, no translation of CR or NL, nothing added or taken out of
//     the bytes (cfmakeraw); CLOCAL, so that no modem line holds the open or the reads.
//   - Not opened exclusively (TIOCEXCL): the flag stays on the device while any other descriptor
//     holds it open, and would refuse the restarted program its own port; it would not keep root
//     out either. What else may open the port is the image's to rule out (no console, no getty).
//   - flush(), as StreamTransport's on the board (Stream::flush(): the output sent) followed by
//     LX200Client's flushInput() (the input read away): waits until the output has left
//     (tcdrain), then discards what came in.
//   - write() returns once the bytes are in the kernel's buffer, as the board's Serial.write() once
//     they are in its UART's: LX200Client's delay runs from there.
//   - available() waits up to 1 ms for a byte instead of returning at once, as the relay's line
//     does (relay_link.h): LX200Client polls it in a loop until its delay expires.
//   - The device is opened on demand, at the first write and again after close() or a failure,
//     at most every 500 ms; while it cannot be, writes fail and no byte comes, so LX200Client's
//     delays expire and the hand controller counts its failures as on a dead line. Each change
//     (cannot be opened, opened, lost) is logged once on stdout.
//   - The descriptor is close-on-exec: a restart (ESP.reset()) leaves the port free for the
//     restarted program.
//   - CYCLOPS_SHC_TRACE set in the environment: every frame written is logged on stderr.
#pragma once

#include "line.h"

#include <cstddef>
#include <cstdint>
#include <string>
#include <vector>

class SerialLink : public Line
{
    public:
        /// `baud`: 57 600 for the board's hand-controller port; refused at open if termios has no
        /// such rate.
        SerialLink(const std::string &device, int baud);
        ~SerialLink() override;

        void flush() override;
        size_t write(const uint8_t *buf, size_t len) override;
        int available() override;
        int read() override;
        void setTimeout(unsigned long ms) override;
        void close() override;

        bool isOpen() const
        {
            return m_fd >= 0;
        }

    private:
        bool open();
        bool fill(int waitMs);
        void lost(const char *what, int err);

        std::string m_device;
        int m_baud;
        int m_fd {-1};
        unsigned long m_lastAttempt {0};
        bool m_saidDown {false};
        std::vector<uint8_t> m_rx;
        std::size_t m_rxPos {0};
};
