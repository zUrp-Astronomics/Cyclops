// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/shim/Arduino.h, what the hand controller needs of Arduino on Linux
// AUTHOR: engineer
// DATE: 2026-10-16 (Serial: either line, #109)
// STATUS: active
//
// Cyclops's code, not a copy: upstream's emulator shim (TeenAstroEmulator/shim/arduino.h) targets
// Windows and SDL2 and is not taken. The hand controller (TeenAstroSHC) and the libraries it
// compiles, built as for its Wemos D1 mini (ARDUINO_ESP8266_WEMOS_D1MINI), use of Arduino:
//   - the types and constants: byte, boolean, HIGH/LOW, INPUT/INPUT_PULLUP/OUTPUT, PROGMEM and the
//     pgm_read_* accessors (flash is ordinary memory here), F(), PSTR();
//   - the clock: millis() and micros() count from the program's start, as from the board's reset,
//     on CLOCK_MONOTONIC (a delay must not jump with the wall clock); delay() sleeps;
//   - the pins: pinMode(), digitalRead(), digitalWrite(), for the buttons (OneButton) only; they go
//     to the HAT backend chosen at run time (src/hat.h): the Pi's GPIO, or the simulated HAT. A
//     negative pin is an absent button (F and f: OneButton does not read pin -1);
//   - Serial, the board's line to the main unit (`Ser`, SmartController.h:9-11): begin() does
//     nothing, the line is the program's (src/line.h: the relay's TCP connection, or the UART, opened
//     with its rate by src/serial_link.h); end(), which the mount-type
//     menu calls before it reboots (Settings_Mount.cpp:138), closes that connection;
//   - ESP.reset() and ESP.restart(): restart the program (src/restart.h), as the board's reset reruns
//     setup();
//   - dtostrf() (shim/dtostrf.h: never past its bound), isfinite()/isnan() unqualified, min()/max()
//     as macros (TeenAstroMountStatus.h).
#pragma once

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <cmath>
#include <ctime>
// The STL is parsed before the min/max macros below, which would otherwise break std::min/max (and
// any header that uses them, included after this one).
#include <algorithm>
#include <chrono>
#include <functional>
#include <limits>
#include <map>
#include <memory>
#include <string>
#include <vector>

using std::isfinite;
using std::isinf;
using std::isnan;

typedef uint8_t byte;
typedef bool boolean;

#define HIGH 1
#define LOW 0
#define INPUT 0
#define OUTPUT 1
#define INPUT_PULLUP 2

#define PROGMEM
#define PSTR(x) (x)
#define F(x) (x)
#define pgm_read_byte(addr) (*(const uint8_t *)(addr))
#define pgm_read_word(addr) (*(const uint16_t *)(addr))
#define pgm_read_dword(addr) (*(const uint32_t *)(addr))
#define pgm_read_float(addr) (*(const float *)(addr))
#define pgm_read_ptr(addr) (*(const void *const *)(addr))
#define strcpy_P strcpy
#define strcmp_P strcmp
#define strlen_P strlen
#define memcpy_P memcpy

unsigned long millis();
unsigned long micros();
void delay(unsigned long ms);
void delayMicroseconds(unsigned int us);
void yield();

void pinMode(int pin, int mode);
int digitalRead(int pin);
void digitalWrite(int pin, int value);

// dtostrf(): bounded, its own header.
#include "dtostrf.h"

#include "Print.h"

class Stream : public Print
{
public:
  virtual int available() = 0;
  virtual int read() = 0;
  virtual int peek() = 0;
  void setTimeout(unsigned long) {}
};

/// The board's serial line: here the program's line, the relay or the UART (src/line.h).
class HardwareSerial : public Stream
{
public:
  void begin(unsigned long) {}
  void end();
  int available() override { return 0; }
  int read() override { return -1; }
  int peek() override { return -1; }
  size_t write(uint8_t) override { return 1; }
};
extern HardwareSerial Serial;

class EspClass
{
public:
  void reset();
  void restart();
};
extern EspClass ESP;

#ifndef max
#define max(a, b) (((a) > (b)) ? (a) : (b))
#endif
#ifndef min
#define min(a, b) (((a) < (b)) ? (a) : (b))
#endif
