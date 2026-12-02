/*
 * SOURCE: cyclops — 4_Firmware/fake-mount/board/shim/IntervalTimer.h, Teensy's IntervalTimer on virtual time
 * AUTHOR: engineer
 * DATE: 2026-10-15
 * STATUS: active
 *
 * Derived from TeenAstroEmulator/shim/IntervalTimer.h of TeenAstro (GPLv3, commit efe66bd), which
 * fires the callbacks from a wall-clock thread. Here they fire on the board's virtual clock
 * (sim.h), from the scheduler of board.cpp and inside the firmware's own waits.
 *
 * What is kept of the Teensy 3.2 timer (Teensyduino core, cores/teensy3/IntervalTimer.h, not in
 * the TeenAstro repository — the build is VERSION 240, a Teensy 3.2):
 * - the period is a whole number of bus cycles, F_BUS = 48 MHz (Teensy 3.2 at its default 96 MHz):
 *   a float period p becomes (uint32)(48 * p - 0.5) cycles, an integer one 48 * p - 1, and the
 *   timer fires every cycles + 1;
 * - `begin` restarts the timer: the first call comes one period later;
 * - `update` changes the period from the next one on, not the one under way;
 * - a period of zero, negative, beyond the counter, or under 36 cycles is refused, as by Teensy.
 * What is not: priorities and nesting. Due callbacks run one after the other, earliest first,
 * each to completion; a callback takes no virtual time.
 * Once the clock reaches `t`, what the devices outside the firmware sent up to `t` reaches their
 * port (sim::devices_until, GnssReceiver.h), as their UART's interrupt would put it there.
 */
#pragma once

#include <cstdint>
#include "sim.h"

class IntervalTimer {
public:
  typedef void (*callback_t)();

  static constexpr double kBusMhz = 48.0;
  static constexpr double kMaxPeriodUs = 4294967295.0 / kBusMhz;

  callback_t cb_ = nullptr;
  double period_us_ = 0.0;  /* the current period, after quantisation */
  double next_us_ = 0.0;    /* virtual time of the next call */

  bool begin(callback_t cb, unsigned int us)
  {
    if (us == 0 || us > kMaxPeriodUs) return false;
    uint32_t cycles = (uint32_t)(kBusMhz * us) - 1;
    return beginCycles(cb, cycles);
  }
  bool begin(callback_t cb, int us) { return us < 0 ? false : begin(cb, (unsigned int)us); }
  bool begin(callback_t cb, unsigned long us) { return begin(cb, (unsigned int)us); }
  bool begin(callback_t cb, long us) { return begin(cb, (int)us); }
  bool begin(callback_t cb, float us)
  {
    if (us <= 0 || us > kMaxPeriodUs) return false;
    uint32_t cycles = (uint32_t)((float)kBusMhz * us - 0.5f);
    return beginCycles(cb, cycles);
  }
  bool begin(callback_t cb, double us) { return begin(cb, (float)us); }

  void update(float us)
  {
    if (us <= 0 || us > kMaxPeriodUs) return;
    uint32_t cycles = (uint32_t)((float)kBusMhz * us - 0.5f);
    if (cycles < 36) return;
    if (cb_) period_us_ = (cycles + 1) / kBusMhz;
  }
  void update(double us) { update((float)us); }
  void update(int us) { update((float)us); }

  void end() { cb_ = nullptr; }
  void priority(int) {}

private:
  bool beginCycles(callback_t cb, uint32_t cycles)
  {
    if (cycles < 36) return false;
    cb_ = cb;
    period_us_ = (cycles + 1) / kBusMhz;
    next_us_ = sim::now_us + period_us_;
    bool known = false;
    for (IntervalTimer* t : sim::timers)
      if (t == this) known = true;
    if (!known) sim::timers.push_back(this);
    return true;
  }
};

namespace sim {

inline void run_isrs_until(double t)
{
  for (;;)
  {
    IntervalTimer* due = nullptr;
    for (IntervalTimer* timer : timers)
    {
      if (!timer->cb_ || timer->next_us_ > t) continue;
      if (!due || timer->next_us_ < due->next_us_) due = timer;
    }
    if (!due) break;
    if (due->next_us_ > now_us) now_us = due->next_us_;
    IntervalTimer::callback_t cb = due->cb_;
    due->next_us_ += due->period_us_;
    cb();
  }
  if (t > now_us) now_us = t;
  devices_until(t);
}

}  // namespace sim
