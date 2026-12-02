/*
 * SOURCE: cyclops — 4_Firmware/fake-mount/board/shim/Teensy3Clock.h, the board's real-time clock
 * AUTHOR: engineer
 * DATE: 2026-10-15
 * STATUS: active
 *
 * Replaces TeenAstroEmulator/shim/Teensy3Clock.h of TeenAstro (GPLv3, commit efe66bd), which reads
 * the wall clock. Here the clock runs on virtual time (sim.h). Its reading at power-on is given by
 * the harness (board.cpp, --rtc-us), which keeps it running while the board is off, as the
 * battery-backed clock of the board does.
 *
 * As on the Teensy 3.2: `get()` gives whole seconds, and `set(t)` restarts the second at t.
 */
#pragma once
#include <cmath>
#include "sim.h"

class Teensy3ClockClass {
public:
  unsigned long get() const { return (unsigned long)std::floor(sim::rtc_now_us() / 1e6); }

  void set(unsigned long t)
  {
    sim::rtc_base_us = 1e6 * (double)t;
    sim::rtc_ref_us = sim::now_us;
  }
};

static Teensy3ClockClass Teensy3Clock;
