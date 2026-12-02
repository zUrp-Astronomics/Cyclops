/*
 * SOURCE: cyclops — 4_Firmware/fake-mount/board/shim/TinyGPS++.h, TinyGPS++: the NMEA parser the firmware feeds
 * AUTHOR: engineer
 * DATE: 2026-10-15
 * STATUS: active — rewritten 2026-10-17 (#132): a parser fed by the simulated receiver (GnssReceiver.h)
 *
 * The firmware keeps a `TinyGPSPlus` (Mount.h:243) and feeds it the bytes of its GNSS port,
 * `GNSS_Serial`, Serial3 on a VERSION 240 board, while the mount is at home or parked
 * (Command_GNSS.cpp:33-38). TinyGPS++ (Mikal Hart, LGPL) is not in the TeenAstro repository; the
 * upstream emulator stubs it with a receiver that never has a fix. This file is Cyclops's own
 * parser, written for the interface the firmware uses (Command_GNSS.cpp), with TinyGPS++'s rules
 * on what the firmware reads:
 * - a sentence counts once its checksum is checked, at its end (`*hh`, then CR or LF); a sentence
 *   with a bad or missing checksum is ignored;
 * - `$--RMC` commits the date and the time, and the position if its status is `A`; `$--GGA`
 *   commits the time, the position and the altitude if its fix quality is not 0, and the HDOP.
 *   Any talker (`GP`, `GN`, …); other sentences are ignored. Here, unlike TinyGPS++, an empty
 *   field commits nothing: a receiver without a fix sends empty time and date fields, which
 *   TinyGPS++ would commit as 00:00:00. The firmware cannot tell: it takes the time only with a
 *   valid position (`iSGNSSValid`, Command_GNSS.cpp:59-68), which a sentence without a fix never
 *   commits;
 * - `isValid()` once a value has been committed; `age()` the milliseconds since its last commit
 *   (`millis()`, the virtual clock), and ULONG_MAX before; `isUpdated()` set by a commit, cleared
 *   by reading the value (as TinyGPS++: the firmware reads copies, Command_GNSS.cpp:44-45, 96-97,
 *   142-143, so the flags of `mount.gnss` it tests stay set once a value came).
 * Latitude and longitude are in degrees, north and east positive, as TinyGPS++ gives them.
 */
#pragma once

#include <climits>
#include <cstdint>
#include <cstdlib>
#include <cstring>

#include "arduino.h"

struct TinyGPSValue_ {
    bool valid = false;
    bool updated = false;
    unsigned long last_commit = 0;
    void commit() { valid = updated = true; last_commit = millis(); }
    bool isValid() const { return valid; }
    bool isUpdated() const { return updated; }
    uint32_t age() const { return valid ? (uint32_t)(millis() - last_commit) : (uint32_t)ULONG_MAX; }
};

struct TinyGPSLocation : TinyGPSValue_ {
    double lat_ = 0.0, lng_ = 0.0;
    double lat() { updated = false; return lat_; }
    double lng() { updated = false; return lng_; }
};

struct TinyGPSDate : TinyGPSValue_ {
    uint16_t y_ = 2000;
    uint8_t m_ = 0, d_ = 0;
    uint16_t year() { updated = false; return y_; }
    uint8_t month() { updated = false; return m_; }
    uint8_t day() { updated = false; return d_; }
};

struct TinyGPSTime : TinyGPSValue_ {
    uint8_t h_ = 0, mi_ = 0, s_ = 0, cs_ = 0;
    uint8_t hour() { updated = false; return h_; }
    uint8_t minute() { updated = false; return mi_; }
    uint8_t second() { updated = false; return s_; }
    uint8_t centisecond() { updated = false; return cs_; }
};

struct TinyGPSHDOP : TinyGPSValue_ {
    double hdop_ = 0.0;
    double hdop() { updated = false; return hdop_; }
};

struct TinyGPSAltitude : TinyGPSValue_ {
    double meters_ = 0.0;
    double meters() { updated = false; return meters_; }
};

class TinyGPSPlus {
public:
    TinyGPSLocation location;
    TinyGPSDate date;
    TinyGPSTime time;
    TinyGPSHDOP hdop;
    TinyGPSAltitude altitude;

    /* Takes one byte of the GNSS port; true when it ends a sentence that was taken. */
    bool encode(char c)
    {
        chars_++;
        if (c == '$') {
            len_ = 0;
            in_ = true;
            return false;
        }
        if (!in_) return false;
        if (c == '\r' || c == '\n') {
            in_ = false;
            buf_[len_] = 0;
            return sentence();
        }
        if (len_ + 1 >= sizeof buf_) {
            in_ = false;
            return false;
        }
        buf_[len_++] = c;
        return false;
    }

    uint32_t charsProcessed() const { return chars_; }

private:
    char buf_[96];
    size_t len_ = 0;
    bool in_ = false;
    uint32_t chars_ = 0;

    static int hex(char c)
    {
        if (c >= '0' && c <= '9') return c - '0';
        if (c >= 'A' && c <= 'F') return c - 'A' + 10;
        if (c >= 'a' && c <= 'f') return c - 'a' + 10;
        return -1;
    }

    /* `ddmm.mmmm` (or `dddmm.mmmm`) and its hemisphere, in degrees. */
    static bool angle(const char* v, const char* hemi, double& out)
    {
        if (!*v || !*hemi) return false;
        double raw = atof(v);
        double deg = (double)(int)(raw / 100.0);
        out = deg + (raw - 100.0 * deg) / 60.0;
        if (*hemi == 'S' || *hemi == 'W') out = -out;
        return true;
    }

    static bool clock(const char* v, TinyGPSTime& t)
    {
        if (strlen(v) < 6) return false;
        t.h_ = (uint8_t)((v[0] - '0') * 10 + (v[1] - '0'));
        t.mi_ = (uint8_t)((v[2] - '0') * 10 + (v[3] - '0'));
        t.s_ = (uint8_t)((v[4] - '0') * 10 + (v[5] - '0'));
        t.cs_ = v[6] == '.' ? (uint8_t)atoi(v + 7) : 0;
        return true;
    }

    static bool calendar(const char* v, TinyGPSDate& d)
    {
        if (strlen(v) != 6) return false;
        d.d_ = (uint8_t)((v[0] - '0') * 10 + (v[1] - '0'));
        d.m_ = (uint8_t)((v[2] - '0') * 10 + (v[3] - '0'));
        d.y_ = (uint16_t)(2000 + (v[4] - '0') * 10 + (v[5] - '0'));
        return true;
    }

    bool sentence()
    {
        char* star = strrchr(buf_, '*');
        if (!star || hex(star[1]) < 0 || hex(star[2]) < 0 || star[3] != 0) return false;
        uint8_t sum = 0;
        for (char* p = buf_; p < star; p++) sum ^= (uint8_t)*p;
        if (sum != hex(star[1]) * 16 + hex(star[2])) return false;
        *star = 0;

        const char* f[20];
        int n = 0;
        f[n++] = buf_;
        for (char* p = buf_; *p && n < 20; p++)
            if (*p == ',') {
                *p = 0;
                f[n++] = p + 1;
            }
        size_t id = strlen(f[0]);
        if (id != 5) return false;
        const char* type = f[0] + 2;

        if (strcmp(type, "RMC") == 0 && n >= 10) {
            TinyGPSTime t = time;
            TinyGPSDate d = date;
            if (clock(f[1], t)) { time = t; time.commit(); }
            if (calendar(f[9], d)) { date = d; date.commit(); }
            double lat, lng;
            if (f[2][0] == 'A' && angle(f[3], f[4], lat) && angle(f[5], f[6], lng)) {
                location.lat_ = lat;
                location.lng_ = lng;
                location.commit();
            }
            return true;
        }
        if (strcmp(type, "GGA") == 0 && n >= 10) {
            TinyGPSTime t = time;
            if (clock(f[1], t)) { time = t; time.commit(); }
            double lat, lng;
            if (atoi(f[6]) > 0 && angle(f[2], f[3], lat) && angle(f[4], f[5], lng)) {
                location.lat_ = lat;
                location.lng_ = lng;
                location.commit();
                if (f[9][0]) {
                    altitude.meters_ = atof(f[9]);
                    altitude.commit();
                }
            }
            if (f[8][0]) {
                hdop.hdop_ = atof(f[8]);
                hdop.commit();
            }
            return true;
        }
        return false;
    }
};
