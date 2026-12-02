/*
 * SOURCE: cyclops — 4_Firmware/fake-mount/board/shim/GnssReceiver.h, the GNSS receiver on the board's GNSS port
 * AUTHOR: engineer
 * DATE: 2026-10-17
 * STATUS: active
 *
 * A GNSS receiver wired to the board's GNSS port (`GNSS_Serial`, Serial3 on a VERSION 240 board,
 * Pins.TeenAstro.h), simulated by the harness, not by the firmware: the firmware reads it as on the
 * board, through its UART and its NMEA parser (TinyGPS++.h), when and as it reads it
 * (Command_GNSS.cpp:28-57 ; Application.cpp:125-130).
 *
 * The receiver, as the harness sets it (board.cpp, `--gnss` and the `gnss` request):
 * - absent: the line carries nothing (the default, the board as it was before #132);
 * - without a fix: once a second, `$GPRMC` with status `V` and `$GPGGA` with fix quality 0, their
 *   time, date and position fields empty;
 * - with a fix: once a second, at each whole second of its own UTC, `$GPRMC` (status `A`) and
 *   `$GPGGA` (quality 1, 8 satellites), stamped with that second, with its position, altitude and
 *   HDOP. Its UTC is the harness's: it runs with virtual time, and need not agree with the board's
 *   clock.
 * The sentences go on the line at 9600 bauds, 8N1, as the firmware opens the port
 * (Application.cpp:67): one byte every 1041.67 µs, each reaching the port when its last bit does.
 * The port is the UART of shim/arduino.h: closed until `begin`, closed by `end` (a reboot), a
 * receive buffer of 63 bytes — the Teensyduino core's 64-byte ring for Serial3 on a Teensy 3.2
 * (SERIAL3_RX_BUFFER_SIZE), not in the TeenAstro repository — where a byte that finds it full is
 * lost. As on the board, the bytes reach the buffer while the firmware waits (`delay`), as an
 * interrupt would put them there: the probe of setup() (Application.cpp:125-130) sees them.
 */
#pragma once

#include <cmath>
#include <cstdio>
#include <ctime>
#include <deque>

#include "arduino.h"
#include "sim.h"

namespace gnss {

enum Mode { ABSENT = 0, NOFIX = 1, FIX = 2 };

static constexpr double kByteUs = 1e7 / 9600.0; /* 10 bits at 9600 bauds */

struct Receiver {
    int mode = ABSENT;
    /* Its UTC, in microseconds since the Unix epoch, at board time 0. */
    double utc0_us = 0.0;
    double lat = 0.0, lon = 0.0, alt = 0.0, hdop = 1.0;
    /* Board time of the next pair of sentences. */
    double next_us = 0.0;
};

static Receiver receiver;

struct Byte {
    double t_us;
    uint8_t byte;
};
static std::deque<Byte> line; /* on its way to the port, in time order */

/* `ddmm.mmmmm,N` or `dddmm.mmmmm,E`, from degrees. */
inline void put_angle(char* out, size_t n, double v, int deg_digits, char pos, char neg)
{
    char hemi = v < 0 ? neg : pos;
    v = std::fabs(v);
    int d = (int)v;
    double m = (v - d) * 60.0;
    if (m >= 59.999995) {
        d += 1;
        m = 0.0;
    }
    snprintf(out, n, "%0*d%08.5f,%c", deg_digits, d, m, hemi);
}

inline void send(double t_us, const char* body)
{
    uint8_t sum = 0;
    for (const char* p = body; *p; p++) sum ^= (uint8_t)*p;
    char sentence[128];
    snprintf(sentence, sizeof sentence, "$%s*%02X\r\n", body, sum);
    /* The line is busy until the last byte queued has ended. */
    double t = t_us;
    if (!line.empty() && line.back().t_us > t) t = line.back().t_us;
    for (const char* p = sentence; *p; p++) {
        t += kByteUs;
        line.push_back(Byte{t, (uint8_t)*p});
    }
}

/* The pair of sentences the receiver starts at board time `t_us`. */
inline void burst(double t_us)
{
    char body[112];
    if (receiver.mode == NOFIX) {
        send(t_us, "GPRMC,,V,,,,,,,,,,N");
        send(t_us, "GPGGA,,,,,,0,00,99.99,,,,,,");
        return;
    }
    long long s = llround((receiver.utc0_us + t_us) / 1e6);
    time_t secs = (time_t)s;
    struct tm u;
    gmtime_r(&secs, &u);
    char hms[16], dmy[8], lat[24], lon[24];
    snprintf(hms, sizeof hms, "%02d%02d%02d.00", u.tm_hour, u.tm_min, u.tm_sec);
    snprintf(dmy, sizeof dmy, "%02d%02d%02d", u.tm_mday, u.tm_mon + 1, u.tm_year % 100);
    put_angle(lat, sizeof lat, receiver.lat, 2, 'N', 'S');
    put_angle(lon, sizeof lon, receiver.lon, 3, 'E', 'W');
    snprintf(body, sizeof body, "GPRMC,%s,A,%s,%s,0.00,0.00,%s,,,A", hms, lat, lon, dmy);
    send(t_us, body);
    snprintf(body, sizeof body, "GPGGA,%s,%s,%s,1,08,%.2f,%.1f,M,0.0,M,,", hms, lat, lon,
             receiver.hdop, receiver.alt);
    send(t_us, body);
}

/* The first board time at or after `t_us` where the receiver's UTC is a whole second. */
inline double next_second(double t_us)
{
    double utc = receiver.utc0_us + t_us;
    double into = std::fmod(utc, 1e6);
    if (into < 0) into += 1e6;
    return into == 0 ? t_us : t_us + (1e6 - into);
}

/* The harness sets the receiver, from board time `now_us` on. */
inline void configure(int mode, double utc0_us, double lat, double lon, double alt, double hdop,
                      double now_us)
{
    receiver.mode = mode;
    receiver.utc0_us = utc0_us;
    receiver.lat = lat;
    receiver.lon = lon;
    receiver.alt = alt;
    receiver.hdop = hdop;
    receiver.next_us = next_second(now_us);
}

}  // namespace gnss

namespace sim {

/* What the receiver sent up to `t` reaches the port. Called by run_isrs_until (IntervalTimer.h),
 * so before every loop turn, every byte delivered to another port, and during the firmware's
 * waits. Only the firmware reads the port, outside of these calls: delivering a byte late within
 * one call changes nothing it can see. */
inline void devices_until(double t)
{
    while (gnss::receiver.mode != gnss::ABSENT && gnss::receiver.next_us <= t) {
        gnss::burst(gnss::receiver.next_us);
        gnss::receiver.next_us += 1e6;
    }
    while (!gnss::line.empty() && gnss::line.front().t_us <= t) {
        Serial3.deliver(gnss::line.front().byte);
        gnss::line.pop_front();
    }
}

}  // namespace sim
