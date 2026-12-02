// Arduino's dtostrf(), with its signature (upstream calls it), which carries no size: `value` with
// `precision` decimals, right-aligned in `width` characters (left-aligned if `width` is negative),
// into `out`.
//
// It never writes more than dtostrf_bound(width, precision) bytes, its NUL included: the larger of
// DTOSTRF_MIN_BOUND and the field the call asks, |width| + precision + 2 (the digits of the field,
// the point, the NUL). A text that does not fit is not cut — a number cut short shows another
// number — but written `?`, aligned in the field: as upstream writes an unknown magnitude (`?.?`,
// u8g2_ext_catalog.cpp:192). The infinities and NaN are the C library's `inf` and `nan`, which fit.
//
// The bound holds for every call upstream makes, each a constant width and precision into a buffer
// of its own (efe66bd; tests/unit_tests.cpp holds them, copied there by hand):
//   u8g2_ext_catalog.cpp:196   line[32]      4, 1   bound 8
//   u8g2_ext_catalog.cpp:201   mfs[8]        4, 1   bound 8
//   u8g2_ext_catalog.cpp:202   mf2s[8]       4, 1   bound 8
//   u8g2_ext_catalog.cpp:229   seps[16]      5, 1   bound 8
//   u8g2_ext_catalog.cpp:246   pers[16]      7, 2   bound 11
//   u8g2_ext_catalog.cpp:247   pers[16]      7, 1   bound 10
//   u8g2_ext_catalog.cpp:307   line[32]      3, 1   bound 8
//   u8g2_ext_input.cpp:253     outstr[15]    the input screens' len and dec, at most 10, 0 (bound
//                                            12), 8, 3 (13) and 6, 4 (12) (TeenAstroSHC/*.cpp)
// DTOSTRF_MIN_BOUND is the smallest of those buffers, 8: a field narrower than its value (an
// elevation of 8 000 m in a field of 2, Settings_TimeSite.cpp:230) still shows whole.
#pragma once

#include <cstdio>
#include <cstdlib>
#include <cstring>

constexpr int DTOSTRF_MIN_BOUND = 8;

inline int dtostrf_bound(signed char width, unsigned char precision)
{
  const int field = std::abs(static_cast<int>(width)) + static_cast<int>(precision) + 2;
  return field > DTOSTRF_MIN_BOUND ? field : DTOSTRF_MIN_BOUND;
}

inline char *dtostrf(double value, signed char width, unsigned char precision, char *out)
{
  const int bound = dtostrf_bound(width, precision);
  // The text's length first: one too long for the bound never reaches `out`, even cut.
  const int n = std::snprintf(nullptr, 0, "%*.*f", static_cast<int>(width), static_cast<int>(precision), value);
  if (n >= 0 && n < bound)
  {
    std::snprintf(out, static_cast<std::size_t>(bound), "%*.*f", static_cast<int>(width), static_cast<int>(precision),
                  value);
    return out;
  }
  // Too long: `?`, in the field.
  int w = std::abs(static_cast<int>(width));
  if (w > bound - 1)
    w = bound - 1;
  std::snprintf(out, static_cast<std::size_t>(bound), width < 0 ? "%-*s" : "%*s", w, "?");
  return out;
}
