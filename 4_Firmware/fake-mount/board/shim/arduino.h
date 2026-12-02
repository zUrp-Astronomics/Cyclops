/*
 * SOURCE: cyclops — 4_Firmware/fake-mount/board/shim/arduino.h, the Arduino/Teensy core of the fake board
 * AUTHOR: engineer
 * DATE: 2026-10-15 (the step lines: 2026-10-21, #239)
 * STATUS: active
 *
 * Derived from TeenAstroEmulator/shim/arduino.h of TeenAstro (GPLv3, commit efe66bd). What changed:
 * - time: `micros()`, `millis()` read the virtual clock (sim.h), never the wall clock; `delay()` and
 *   `delayMicroseconds()` advance it, interrupts running, as a busy wait does on the board. The
 *   counters do not wrap: `unsigned long` is 64 bits here, 32 on the Teensy (wrap after 71 min
 *   for micros(), 49.7 days for millis());
 * - serial ports: `Serial` (USB) and `Serial1` (hand-controller port) carry bytes to and from the
 *   harness (SerialPort below); `Serial3`, the GNSS port of a VERSION 240 board, receives from the
 *   simulated receiver (GnssReceiver.h, #132); `Serial2`, the focuser's, is wired to nothing;
 * - `digitalRead()` returns HIGH, the idle level of the ST4 inputs, the only pins the firmware
 *   reads: no ST4 button is ever pressed;
 * - `digitalWrite()` and `digitalWriteFast()` keep the level written, and the motors' step
 *   pulses are counted from it (sim.h, #239).
 *
 * `Arduino.h` includes this file: the firmware spells it both ways, and Linux is case-sensitive.
 */
#pragma once

#include <cstdio>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <cstdlib>
#include <deque>
#include <algorithm>
#include "sim.h"
using std::isnan;
using std::isfinite;

typedef uint8_t byte;
typedef unsigned short ushort;

#ifndef max
#define max(a,b) (((a)>(b))?(a):(b))
#endif
#ifndef min
#define min(a,b) (((a)<(b))?(a):(b))
#endif

/* ------------------------------------------------------------------ */
/*  Constants that Arduino.h normally provides                         */
/* ------------------------------------------------------------------ */
#ifndef M_PI
#define M_PI 3.14159265358979323846
#endif
#ifndef M_PI_2
#define M_PI_2 1.57079632679489661923
#endif
#ifndef M_PI_4
#define M_PI_4 0.78539816339744830962
#endif
#ifndef PI
#define PI M_PI
#endif
#ifndef HALF_PI
#define HALF_PI M_PI_2
#endif
#ifndef TWO_PI
#define TWO_PI (2.0 * M_PI)
#endif
#ifndef DEG_TO_RAD
#define DEG_TO_RAD (M_PI / 180.0)
#endif
#ifndef RAD_TO_DEG
#define RAD_TO_DEG (180.0 / M_PI)
#endif
#ifndef RAD_TO_HOUR
#define RAD_TO_HOUR (12.0 / M_PI)
#endif
#ifndef HOUR_TO_RAD
#define HOUR_TO_RAD (M_PI / 12.0)
#endif

/* ------------------------------------------------------------------ */
/*  GPIO constants                                                     */
/* ------------------------------------------------------------------ */
#define HIGH 1
#define LOW 0
#define INPUT 0
#define OUTPUT 1
#define INPUT_PULLUP 2
#define INPUT_PULLDOWN 3

/* ------------------------------------------------------------------ */
/*  AVR/ESP compatibility macros                                       */
/* ------------------------------------------------------------------ */
#define PROGMEM
#define pgm_read_byte(addr) (*(const uint8_t *)(addr))
#define pgm_read_word(addr) (*(const uint16_t *)(addr))
#define pgm_read_dword(addr) (*(const uint32_t *)(addr))
#define pgm_read_float(addr) (*(const float *)(addr))
#define pgm_read_ptr(addr) (*(const void* const*)(addr))
#define strcpy_P strcpy
#define strcmp_P strcmp
#define strlen_P strlen
#define memcpy_P memcpy
#define F(x) (x)
#define PSTR(x) (x)

/* ------------------------------------------------------------------ */
/*  Bit manipulation macros                                            */
/* ------------------------------------------------------------------ */
#define bitRead(value, bit) (((value) >> (bit)) & 0x01)
#define bitWrite(value, bit, bitvalue) \
  ((bitvalue) ? ((value) |= (1UL << (bit))) : ((value) &= ~(1UL << (bit))))
#define bitSet(value, bit) ((value) |= (1UL << (bit)))
#define bitClear(value, bit) ((value) &= ~(1UL << (bit)))
#define bit(b) (1UL << (b))

/* ------------------------------------------------------------------ */
/*  Time: the virtual clock                                            */
/* ------------------------------------------------------------------ */
inline unsigned long micros() { return (unsigned long)sim::now_us; }
inline unsigned long millis() { return (unsigned long)(sim::now_us / 1000.0); }
inline void delay(unsigned long ms) { sim::wait_us(1000.0 * (double)ms); }
inline void delayMicroseconds(unsigned int us) { sim::wait_us((double)us); }
inline void yield() {}

/* ------------------------------------------------------------------ */
/*  Interrupts: nothing preempts anything (see IntervalTimer.h)        */
/* ------------------------------------------------------------------ */
inline void cli() {}
inline void sei() {}
inline void interrupts() {}
inline void noInterrupts() {}

/* ------------------------------------------------------------------ */
/*  GPIO                                                               */
/* ------------------------------------------------------------------ */
inline void pinMode(uint8_t, uint8_t) {}
/* The level written is kept, and a rising edge of a motor's STEP line is a step (sim.h, #239). */
inline void digitalWrite(uint8_t pin, uint8_t level) { sim::pin_write(pin, level); }
inline int  digitalRead(uint8_t) { return HIGH; }
inline void digitalWriteFast(uint8_t pin, uint8_t level) { sim::pin_write(pin, level); }
inline void analogWrite(uint8_t, int) {}
inline int  analogRead(uint8_t) { return 0; }

/* ------------------------------------------------------------------ */
/*  dtostrf (float-to-string)                                          */
/* ------------------------------------------------------------------ */
inline char* dtostrf(double val, signed char width, unsigned char prec, char* buf) {
    char fmt[16];
    sprintf(fmt, "%%%d.%df", width, prec);
    sprintf(buf, fmt, val);
    return buf;
}

/* ------------------------------------------------------------------ */
/*  Arduino random(): the C library's, never seeded, so deterministic  */
/* ------------------------------------------------------------------ */
inline long random(long max) { return max <= 0 ? 0 : rand() % max; }
inline long random(long min, long max) {
    if (min >= max) return min;
    return min + (rand() % (max - min));
}

/* ------------------------------------------------------------------ */
/*  Teensy NVIC / SCB stubs                                            */
/* ------------------------------------------------------------------ */
static uint32_t SCB_SHPR3 = 0;
#define NVIC_SET_PRIORITY(irq, prio) ((void)0)
#define IRQ_PIT_CH0 0
#define IRQ_PIT_CH1 1
#define IRQ_PIT_CH2 2

/* ------------------------------------------------------------------ */
/*  Stream                                                             */
/* ------------------------------------------------------------------ */
#include "Print.h"

class Stream : public Print {
public:
    virtual ~Stream() {}

    virtual int available() = 0;
    virtual int read() = 0;
    virtual int peek() = 0;
    virtual size_t write(uint8_t b) override = 0;
    using Print::write;
    virtual void flush() {}

    void setTimeout(unsigned long ms) { m_timeout = ms; }
    unsigned long getTimeout() const { return m_timeout; }

protected:
    unsigned long m_timeout = 1000;
};

/* ------------------------------------------------------------------ */
/*  Serial ports                                                       */
/*                                                                     */
/*  A wired port (`port` >= 0) receives the bytes the harness delivers */
/*  (board.cpp) and hands what the firmware writes to sim::emit.       */
/*  - USB (`always_open`): Teensy's USB serial ignores begin() and     */
/*    end(); it carries bytes from power-on.                           */
/*  - Serial1: a UART. Closed until begin(), closed again by end():    */
/*    closed, it loses what arrives and sends nothing. Opened at       */
/*    another rate than the line's (`line_baud`, :SBn#), it carries    */
/*    nothing either. Its receive buffer holds `rx_capacity` bytes;    */
/*    a byte that finds it full is lost.                               */
/*  Bytes go out at the instant of the write: the transmit buffer and  */
/*  the time a write may block on it are not modelled.                 */
/* ------------------------------------------------------------------ */
struct SerialPort : public Stream {
    using Print::write;
    int port;
    bool always_open;
    unsigned long line_baud;
    size_t rx_capacity;
    bool open = false;
    unsigned long baud = 0;
    double opened_at_us = 0.0;
    std::deque<uint8_t> rx;

    SerialPort(int port_, bool always_open_, unsigned long line_baud_, size_t rx_capacity_)
        : port(port_), always_open(always_open_), line_baud(line_baud_), rx_capacity(rx_capacity_) {}

    bool carrying() const {
        if (port < 0) return false;
        if (always_open) return true;
        return open && (line_baud == 0 || baud == line_baud);
    }
    /* A byte reaches the port from the line. */
    void deliver(uint8_t b) {
        if (!carrying() || rx.size() >= rx_capacity) return;
        rx.push_back(b);
    }

    void begin(unsigned long b) {
        open = true;
        baud = b;
        opened_at_us = sim::now_us;
    }
    void end() {
        if (always_open) return;
        open = false;
        rx.clear();
    }
    int available() override { return (int)rx.size(); }
    int read() override {
        if (rx.empty()) return -1;
        int b = rx.front();
        rx.pop_front();
        return b;
    }
    int peek() override { return rx.empty() ? -1 : rx.front(); }
    size_t write(uint8_t b) override {
        /* The GNSS receiver takes nothing from the board (and the firmware sends it nothing). */
        if (carrying() && port != sim::PORT_GNSS) sim::emit(port, b);
        return 1;
    }
    void setRX(int) {}
    void setTX(int) {}
};

/* USB: no receive limit is modelled. Serial1: 63 bytes, what a 64-byte ring buffer holds, the
 * size the Teensyduino core gives Serial1 on a Teensy 3.2 (SERIAL1_RX_BUFFER_SIZE). The core is not
 * in the TeenAstro repository, and the contract leaves this size to a test on a board [carte 2]:
 * the harness can change it (board.cpp, --shc-rx-capacity). */
static SerialPort Serial(sim::PORT_USB, true, 0, 1u << 20);
static SerialPort Serial1(sim::PORT_SHC, false, 57600, 63);
static SerialPort Serial2(-1, false, 0, 0);
/* Serial3, the GNSS port: 9600 bauds (Application.cpp:67), the 64-byte ring of the Teensyduino
 * core (SERIAL3_RX_BUFFER_SIZE), 63 bytes held. Its bytes come from GnssReceiver.h. */
static SerialPort Serial3(sim::PORT_GNSS, false, 9600, 63);

/* ------------------------------------------------------------------ */
/*  MISO / SPI pin constants                                           */
/* ------------------------------------------------------------------ */
#define MISO 12
#define MOSI 11
#define SCK 13
