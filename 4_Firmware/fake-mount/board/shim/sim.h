/*
 * SOURCE: cyclops — 4_Firmware/fake-mount/board/shim/sim.h, the virtual clock of the fake board
 * AUTHOR: engineer
 * DATE: 2026-10-15 (the step lines: 2026-10-21, #239)
 * STATUS: active
 *
 * The board's time is virtual: it moves only when the harness asks it to (board.cpp, `run`), or
 * when the firmware itself waits (`delay`, `delayMicroseconds`). While it moves, the interrupt
 * timers of the firmware (`IntervalTimer`, IntervalTimer.h) fire at their own virtual instants,
 * one after the other in time order; the main loop does not run during a wait, as on the board.
 *
 * Everything here is `static`: the board is compiled as a single translation unit (board.cpp).
 */
#pragma once

#include <cstdint>
#include <cmath>
#include <deque>
#include <vector>

class IntervalTimer;

namespace sim {

/* Virtual time of the board, in microseconds since power-on. */
static double now_us = 0.0;

/* Every IntervalTimer that was begun at least once, in order of first `begin`. */
static std::vector<IntervalTimer*> timers;

/* The real-time clock (Teensy3Clock.h): its reading, in microseconds since the Unix epoch, was
 * `rtc_base_us` at board time `rtc_ref_us`. It runs at the speed of virtual time. */
static double rtc_base_us = 0.0;
static double rtc_ref_us = 0.0;

inline double rtc_now_us() { return rtc_base_us + (now_us - rtc_ref_us); }

/* The serial ports wired to the outside, as the harness names them. */
enum Port { PORT_USB = 0, PORT_SHC = 1 };

/* The GNSS port: wired to the receiver of GnssReceiver.h, not to the harness's lines. */
static constexpr int PORT_GNSS = 2;

/* Every byte the firmware writes on a wired port, with the virtual time of the write. board.cpp
 * hands them to the harness at the end of each request. */
struct TxByte {
  int port;
  double t_us;
  uint8_t byte;
};
static std::vector<TxByte> tx_log;

inline void emit(int port, uint8_t byte) { tx_log.push_back(TxByte{port, now_us, byte}); }

/* Fires every timer due up to `t`, in time order, then leaves the clock at `t`. Defined in
 * IntervalTimer.h, once the timer class is complete. */
inline void run_isrs_until(double t);

/* What the devices outside the firmware (the GNSS receiver) sent up to `t` reaches its port.
 * Defined in GnssReceiver.h. */
inline void devices_until(double t);

/* A wait of the firmware: the interrupts run, the loop does not. */
inline void wait_us(double d)
{
  if (d > 0) run_isrs_until(now_us + d);
}

/* ---- The motors' step lines (#239) ----
 *
 * The level of every digital output, as the firmware last wrote it (digitalWrite,
 * digitalWriteFast: arduino.h). Pin numbers are the firmware's (Pins.TeenAstro.h); a pin of -1
 * ("none") is 255 here, written to and never read.
 *
 * Each motor's step pulses are counted where the driver would see them: a rising edge of its STEP
 * line is one (micro)step, in the sense its DIR line gives at that edge. Nothing of the firmware's
 * state is read: not `pos`, not `dir`. The count is signed in the firmware's axis sense with the
 * motor not reversed: DIR's level is taken back through the board's wiring (`Axis<n>Reverse` of
 * Pins.TeenAstro.h, 1 on a VERSION 240 board, Timer.cpp:331-339), so a step towards a growing
 * `pos` is +1 when the motor's own reverse (`:SXMR`) is off, -1 when it is on — as the shaft
 * turns.
 *
 * Every change of the count is kept with its instant, at most `capacity` of them (board.cpp,
 * --step-history), until the harness takes them (board.cpp, `steps`; and before a reboot ends the
 * process). Beyond, the oldest change is dropped, counted in `lost`, and the last one dropped is
 * kept apart (`dropped`): the count stays known at every instant, the history does not.
 *
 * Only a change at or before `horizon_us` is dropped: the instant the harness asked the board to
 * run to, which its clock reaches. The board runs beyond it in its own waits that outlast the
 * request: a reboot's second (board.cpp, `reboot`), and the waits of `setup()` at power-on (the
 * horizon is then 0). Those changes are all kept, since a reading inside that time needs every
 * one of them to give the count then: at most what the motors step in that time. */
static uint8_t pin_level[256];

/* The instant up to which the harness asked the board to run (board.cpp, run_until). */
static double horizon_us = 0.0;

struct StepChange {
  double t_us;
  long long count;  /* the count after the change */
};

struct Motor {
  int step_pin = -1;
  int dir_pin = -1;
  bool wiring_reversed = false;
  long long count = 0;
  std::deque<StepChange> kept;  /* oldest first */
  size_t capacity = 65536;      /* board.cpp, --step-history */
  unsigned long long lost = 0;
  StepChange dropped{0.0, 0};   /* the last change dropped, if `lost` */

  void wire(int step, int dir, bool reversed)
  {
    step_pin = step;
    dir_pin = dir;
    wiring_reversed = reversed;
  }

  void step()
  {
    bool forward = (pin_level[(uint8_t)dir_pin] != 0) != wiring_reversed;
    count += forward ? 1 : -1;
    kept.push_back(StepChange{now_us, count});
    while (kept.size() > capacity && kept.front().t_us <= horizon_us)
    {
      dropped = kept.front();
      kept.pop_front();
      lost++;
    }
  }
};

/* Axis 1 (RA / azimuth) and axis 2 (Dec / altitude), wired by board.cpp at power-on. */
static Motor motors[2];

inline void pin_write(uint8_t pin, uint8_t level)
{
  bool rising = pin_level[pin] == 0 && level != 0;
  pin_level[pin] = level != 0;
  if (!rising) return;
  for (Motor& motor : motors)
    if (motor.step_pin >= 0 && (uint8_t)motor.step_pin == pin) motor.step();
}

}  // namespace sim
