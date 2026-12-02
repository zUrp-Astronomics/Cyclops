/*
 * SOURCE: cyclops — 4_Firmware/fake-mount/board/shim/Print.h, Arduino's Print class
 * AUTHOR: engineer
 * DATE: 2026-10-15
 * STATUS: active
 *
 * Derived from TeenAstroEmulator/shim/Print.h of TeenAstro (GPLv3, commit efe66bd). One change:
 * `println` ends the line with "\r\n", as Arduino's Print does (the upstream shim wrote "\n").
 * Numbers are formatted by printf, which differs from Arduino's printFloat only for NaN, the
 * infinities and values beyond 4294967040 ("nan", "inf", "ovf" there). Only debug output of the
 * firmware prints numbers (Command_T.cpp, on the USB port).
 */
#pragma once
#include <cstdint>
#include <cstdio>
#include <cstring>

class Print {
public:
    virtual ~Print() {}
    virtual size_t write(uint8_t b) { (void)b; return 1; }
    virtual size_t write(const uint8_t* buf, size_t len) {
        size_t n = 0;
        for (size_t i = 0; i < len; i++) n += write(buf[i]);
        return n;
    }
    size_t write(const char* str) {
        if (!str) return 0;
        return write((const uint8_t*)str, strlen(str));
    }

    size_t print(const char* s) {
        size_t n = 0;
        while (*s) { write((uint8_t)*s++); n++; }
        return n;
    }
    size_t print(char c) { return write((uint8_t)c); }
    size_t print(int val) { char buf[16]; sprintf(buf, "%d", val); return print(buf); }
    size_t print(unsigned int val) { char buf[16]; sprintf(buf, "%u", val); return print(buf); }
    size_t print(long val) { char buf[24]; sprintf(buf, "%ld", val); return print(buf); }
    size_t print(unsigned long val) { char buf[24]; sprintf(buf, "%lu", val); return print(buf); }
    size_t print(double val, int prec = 2) {
        char fmt[16], buf[64];
        sprintf(fmt, "%%.%df", prec);
        snprintf(buf, sizeof buf, fmt, val);
        return print(buf);
    }
    size_t println() { return print("\r\n"); }
    size_t println(const char* s) { return print(s) + println(); }
    size_t println(char c) { return print(c) + println(); }
    size_t println(int val) { return print(val) + println(); }
    size_t println(unsigned int val) { return print(val) + println(); }
    size_t println(long val) { return print(val) + println(); }
    size_t println(unsigned long val) { return print(val) + println(); }
    size_t println(double val, int prec = 2) { return print(val, prec) + println(); }
};
