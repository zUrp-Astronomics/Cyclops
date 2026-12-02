/*
 * SOURCE: cyclops — 4_Firmware/fake-mount/board/shim/Encoder.h, Teensy Encoder library: encoders that never turn
 * AUTHOR: engineer
 * DATE: 2026-10-15
 * STATUS: active
 *
 * Copied from TeenAstroEmulator/shim/Encoder.h of TeenAstro (GPLv3, commit efe66bd).
 * Unchanged, apart from this header.
 */
/*
 * Encoder.h - Stub for Teensy Encoder library (native tests).
 */
#pragma once
#include <cstdint>

class Encoder {
public:
    Encoder(uint8_t, uint8_t) {}
    long read() { return 0; }
    void write(long) {}
};
