// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/shim/u8g2_ext_hat.h, the HAT's SH1106 on SPI, as a U8G2_EXT
// AUTHOR: engineer
// DATE: 2026-10-16 (the panel driven turned, the HAT's: 2026-10-17, #117)
// STATUS: active
//
// Cyclops's code. The class the first patch builds (patches/0001: SmartController.cpp:48): U8g2ext
// has I2C classes only (u8g2_ext.h), and is not changed. It is U8g2's own
// U8G2_SH1106_128X64_NONAME_F_4W_HW_SPI (U8g2lib.h:2712-2717), derived from U8G2_EXT instead of
// U8G2, with the callbacks of shim/u8x8_hat.cpp instead of Arduino's, and the HAT's pins by
// default, from the HAT's table (src/hat.h): CS 8 (CE0: spidev drives it), DC 24, RST 25. Full buffer (_F_): the patch's
// motive says why. The Makefile includes this header in SmartController.cpp (-include), so the patch
// stays one line.
//
// One thing more, the HAT's (#117): on the Waveshare HAT the panel is mounted 180° from the joystick
// (the human's finding on the card: U8g2's SH1106 driver, as it is, shows the screen upside down to
// whoever holds the joystick's up, GPIO 6, at the top). The display callback is therefore
// cyclops_u8x8_d_sh1106_hat (shim/u8x8_hat.cpp), U8g2's SH1106 driver with its scan turned: the
// panel is driven in U8g2's flip mode 1 (segment remap 0xa0, COM scan 0xc0) from its init on. That is
// the panel's mounting, fixed, below the hand controller: U8g2's rotation stays the hand controller's
// own (U8G2_R0, or U8G2_R2 when « Gaucher », SmartController.cpp:68-73), which turns the screen
// together with the joystick (TeenAstroPad.cpp:250-257), as on its board.
#pragma once

#include <u8g2_ext.h>

#include "../src/hat.h"

extern "C" uint8_t cyclops_u8x8_byte_hat_spi(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr);
extern "C" uint8_t cyclops_u8x8_gpio_and_delay_hat(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr);
extern "C" uint8_t cyclops_u8x8_d_sh1106_hat(u8x8_t *u8x8, uint8_t msg, uint8_t arg_int, void *arg_ptr);

class U8G2_EXT_SH1106_128X64_NONAME_F_4W_HW_SPI : public U8G2_EXT
{
public:
  explicit U8G2_EXT_SH1106_128X64_NONAME_F_4W_HW_SPI(const u8g2_cb_t *rotation, uint8_t cs = hat::pin::CS,
                                                     uint8_t dc = hat::pin::DC, uint8_t reset = hat::pin::RST)
    : U8G2_EXT()
  {
    u8g2_Setup_sh1106_128x64_noname_f(&u8g2, rotation, cyclops_u8x8_byte_hat_spi, cyclops_u8x8_gpio_and_delay_hat);
    // After the setup, which has asked U8g2's driver for its memory layout: the same driver, the
    // panel turned (above).
    getU8x8()->display_cb = cyclops_u8x8_d_sh1106_hat;
    u8x8_SetPin_4Wire_HW_SPI(getU8x8(), cs, dc, reset);
  }
};
