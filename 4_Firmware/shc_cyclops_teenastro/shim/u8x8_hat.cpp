// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/shim/u8x8_hat.cpp, U8g2's byte and GPIO callbacks for the HAT, and what U8x8lib.cpp gave
// AUTHOR: engineer
// DATE: 2026-10-16 (the SH1106 driven turned: 2026-10-17, #117)
// STATUS: active
//
// Cyclops's code. U8x8lib.cpp, the Arduino half of U8g2, is not compiled (nor copied): it speaks to
// Arduino's SPI and Wire. In its place:
//   - the HAT's callbacks, used by the SPI class of u8g2_ext_hat.h: one SPI write per run of bytes
//     of a U8g2 transfer (START..END) sent with the same DC, DC and RST on their GPIO, the delays
//     slept. They go to the HAT backend
//     chosen at run time (src/hat.h): the Pi's spidev and GPIO, or the simulated HAT;
//   - the HAT's display callback, U8g2's SH1106 driver with the panel turned 180° (the HAT mounts it
//     so: shim/u8g2_ext_hat.h);
//   - the three U8x8lib.cpp functions the hand controller's code names: u8x8_SetPin_4Wire_HW_SPI
//     and u8x8_SetPin_HW_I2C (the pins, as U8x8lib.cpp:1748-1753 and :1794-1799 set them), and,
//     for the I2C screens SmartController.cpp still names (SSD1306, SSD1309: never built here, the
//     program passes OLED_SH1106), u8x8_byte_arduino_hw_i2c and u8x8_gpio_and_delay_arduino, which
//     refuse: there is no I2C screen on the HAT.

#include <U8x8lib.h>

#include "../src/hat.h"
#include "../src/journal.h"

#include <cstdio>
#include <ctime>
#include <vector>

namespace
{

std::vector<uint8_t> g_transfer;

/// Sends what was gathered since the transfer started or DC last changed: one SPI write per run
/// of bytes with the same DC (a U8g2 transfer mixes commands and data: SH1106 draw tile).
void flushTransfer()
{
  if (!g_transfer.empty())
    hat::backend().spiWrite(g_transfer.data(), g_transfer.size());
  g_transfer.clear();
}

void sleepNs(unsigned long ns)
{
  struct timespec ts;
  ts.tv_sec = (time_t)(ns / 1000000000UL);
  ts.tv_nsec = (long)(ns % 1000000000UL);
  nanosleep(&ts, nullptr);
}

} // namespace

extern "C" uint8_t cyclops_u8x8_byte_hat_spi(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr)
{
  switch (msg)
  {
  case U8X8_MSG_BYTE_INIT:
    return hat::backend().spiOpen(u8x8->display_info->sck_clock_hz, u8x8->display_info->spi_mode) ? 1 : 0;
  case U8X8_MSG_BYTE_SET_DC:
    flushTransfer();
    hat::backend().setDc(arg_int != 0);
    return 1;
  case U8X8_MSG_BYTE_START_TRANSFER:
    g_transfer.clear();
    return 1;
  case U8X8_MSG_BYTE_SEND:
  {
    const uint8_t *bytes = static_cast<const uint8_t *>(arg_ptr);
    g_transfer.insert(g_transfer.end(), bytes, bytes + arg_int);
    return 1;
  }
  case U8X8_MSG_BYTE_END_TRANSFER:
    flushTransfer();
    return 1;
  default:
    return 0;
  }
}

extern "C" uint8_t cyclops_u8x8_gpio_and_delay_hat(u8x8_t *, uint8_t msg, uint8_t arg_int, void *)
{
  switch (msg)
  {
  case U8X8_MSG_GPIO_AND_DELAY_INIT:
    return 1;
  case U8X8_MSG_DELAY_MILLI:
    sleepNs((unsigned long)arg_int * 1000000UL);
    return 1;
  case U8X8_MSG_DELAY_10MICRO:
    sleepNs((unsigned long)arg_int * 10000UL);
    return 1;
  case U8X8_MSG_DELAY_100NANO:
  case U8X8_MSG_DELAY_NANO:
    return 1; // shorter than a system call
  case U8X8_MSG_GPIO_DC:
    hat::backend().setDc(arg_int != 0);
    return 1;
  case U8X8_MSG_GPIO_RESET:
    hat::backend().setReset(arg_int != 0);
    return 1;
  case U8X8_MSG_GPIO_CS:
    return 1; // CE0, driven by spidev
  default:
    return 1;
  }
}

/// U8g2's SH1106 driver (u8x8_d_ssd1306_128x64_noname.c: u8x8_d_sh1106_128x64_noname), the panel
/// driven turned 180°: its init followed by U8g2's flip mode 1 (0xa0, 0xc0: segments and COM lines
/// scanned the other way; the visible columns stay 2-129, flipmode_x_offset = default_x_offset = 2),
/// and any flip mode asked for taken the other way round (the hand controller asks none: it turns
/// its screen by U8g2's rotation). The rest is the driver's, unchanged.
extern "C" uint8_t cyclops_u8x8_d_sh1106_hat(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr)
{
  switch (msg)
  {
  case U8X8_MSG_DISPLAY_INIT:
  {
    const uint8_t r = u8x8_d_sh1106_128x64_noname(u8x8, msg, arg_int, arg_ptr);
    u8x8_d_sh1106_128x64_noname(u8x8, U8X8_MSG_DISPLAY_SET_FLIP_MODE, 1, nullptr);
    return r;
  }
  case U8X8_MSG_DISPLAY_SET_FLIP_MODE:
    return u8x8_d_sh1106_128x64_noname(u8x8, msg, arg_int != 0 ? 0 : 1, arg_ptr);
  default:
    return u8x8_d_sh1106_128x64_noname(u8x8, msg, arg_int, arg_ptr);
  }
}

void u8x8_SetPin_4Wire_HW_SPI(u8x8_t *u8x8, uint8_t cs, uint8_t dc, uint8_t reset)
{
  u8x8_SetPin(u8x8, U8X8_PIN_CS, cs);
  u8x8_SetPin(u8x8, U8X8_PIN_DC, dc);
  u8x8_SetPin(u8x8, U8X8_PIN_RESET, reset);
}

void u8x8_SetPin_HW_I2C(u8x8_t *u8x8, uint8_t reset, uint8_t clock, uint8_t data)
{
  u8x8_SetPin(u8x8, U8X8_PIN_RESET, reset);
  u8x8_SetPin(u8x8, U8X8_PIN_I2C_CLOCK, clock);
  u8x8_SetPin(u8x8, U8X8_PIN_I2C_DATA, data);
}

static void noI2c()
{
  static bool said = false;
  if (!said)
  {
    said = true;
    journal::err("shc: an I2C screen was asked for; the HAT's screen is the SH1106 on SPI");
  }
}

extern "C" uint8_t u8x8_byte_arduino_hw_i2c(u8x8_t *, uint8_t, uint8_t, void *)
{
  noI2c();
  return 0;
}

extern "C" uint8_t u8x8_gpio_and_delay_arduino(u8x8_t *, uint8_t, uint8_t, void *)
{
  noI2c();
  return 0;
}
