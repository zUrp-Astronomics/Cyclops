// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/shim/arduino.cpp, Arduino's functions on Linux (see Arduino.h)
// AUTHOR: engineer
// DATE: 2026-10-16 (Serial.end(): either line; the restart's motive: 2026-10-16, #109; a missing EEPROM's contrast: 2026-10-17, #117)
// STATUS: active
//
// Cyclops's code: the clock, the pins (to the HAT backend), Serial and ESP of Arduino.h (the
// EEPROM of EEPROM.h: shim/eeprom.cpp).

#include <Arduino.h>

#include "../src/hat.h"
#include "../src/program.h"
#include "../src/line.h"

#include <cerrno>
#include <cstdio>
#include <fcntl.h>
#include <sched.h>
#include <unistd.h>

HardwareSerial Serial;
EspClass ESP;

namespace
{

uint64_t nowUs()
{
  struct timespec ts;
  clock_gettime(CLOCK_MONOTONIC, &ts);
  return (uint64_t)ts.tv_sec * 1000000ULL + (uint64_t)ts.tv_nsec / 1000ULL;
}

/// The program's start, as the board's reset: millis() counts from it. A function's static, not a
/// global: the hand controller's own globals call millis() in their initialisers
/// (SmartController.h: lastpageupdate, time_last_action, top).
uint64_t start()
{
  static const uint64_t s = nowUs();
  return s;
}

} // namespace

unsigned long micros()
{
  return (unsigned long)(nowUs() - start());
}

unsigned long millis()
{
  return (unsigned long)((nowUs() - start()) / 1000ULL);
}

void delay(unsigned long ms)
{
  struct timespec ts;
  ts.tv_sec = (time_t)(ms / 1000UL);
  ts.tv_nsec = (long)(ms % 1000UL) * 1000000L;
  while (nanosleep(&ts, &ts) != 0 && errno == EINTR)
  {
  }
}

void delayMicroseconds(unsigned int us)
{
  struct timespec ts;
  ts.tv_sec = (time_t)(us / 1000000U);
  ts.tv_nsec = (long)(us % 1000000U) * 1000L;
  nanosleep(&ts, nullptr);
}

void yield()
{
  sched_yield();
}

void pinMode(int pin, int mode)
{
  if (pin < 0)
    return; // an absent button (F, f)
  if (mode == INPUT || mode == INPUT_PULLUP)
    hat::backend().inputMode(pin, mode == INPUT_PULLUP);
  // OUTPUT: the hand controller drives no pin itself; the screen's DC and RST are U8g2's (u8x8_hat.cpp).
}

int digitalRead(int pin)
{
  return pin < 0 ? HIGH : hat::backend().read(pin);
}

void digitalWrite(int, int)
{
  // Not called by the hand controller's code (its outputs are the screen's, through U8g2).
}

void HardwareSerial::end()
{
  if (program::link() != nullptr)
    program::link()->close();
}

void EspClass::reset()
{
  program::restart("ESP.reset() from SmartHandController::update()");
}

void EspClass::restart()
{
  program::restart("ESP.restart() from SmartHandController::update()");
}
