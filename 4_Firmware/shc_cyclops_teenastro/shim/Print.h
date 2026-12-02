// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/shim/Print.h, Arduino's Print, what U8g2 needs of it
// AUTHOR: engineer
// DATE: 2026-10-16
// STATUS: active
//
// Cyclops's code. U8g2's classes derive from Print when ARDUINO is defined (U8x8lib.h, U8g2lib.h)
// and implement write(uint8_t); the hand controller prints nothing through it. The print() family
// is kept for completeness.
#pragma once

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>

class Print
{
public:
  virtual ~Print() {}
  virtual size_t write(uint8_t b) = 0;
  virtual size_t write(const uint8_t *buf, size_t len)
  {
    size_t n = 0;
    for (size_t i = 0; i < len; i++)
      n += write(buf[i]);
    return n;
  }
  size_t write(const char *s) { return s == nullptr ? 0 : write((const uint8_t *)s, std::strlen(s)); }
  size_t print(const char *s) { return write(s); }
  size_t print(char c) { return write((uint8_t)c); }
  size_t print(int v) { char b[16]; std::snprintf(b, sizeof b, "%d", v); return print(b); }
  size_t print(unsigned v) { char b[16]; std::snprintf(b, sizeof b, "%u", v); return print(b); }
  size_t print(long v) { char b[24]; std::snprintf(b, sizeof b, "%ld", v); return print(b); }
  size_t print(unsigned long v) { char b[24]; std::snprintf(b, sizeof b, "%lu", v); return print(b); }
  size_t print(double v, int digits = 2) { char b[48]; std::snprintf(b, sizeof b, "%.*f", digits, v); return print(b); }
  size_t println(const char *s = "") { return print(s) + write((uint8_t)'\n'); }
};
