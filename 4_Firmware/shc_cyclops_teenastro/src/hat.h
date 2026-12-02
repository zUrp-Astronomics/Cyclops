// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/hat.h, the Waveshare 1.3" OLED HAT: its pins, and the backend that drives it
// AUTHOR: engineer
// DATE: 2026-10-16 (the HAT's devices, constants, no option: 2026-10-19, #273)
// STATUS: active
//
// The HAT carries the hand controller's screen (SH1106 128x64, factory-wired on the Pi's SPI) and
// its keys (a joystick of four directions and a click, and three keys). Its pins are those of
// Waveshare's manual and schematic, confirmed by ticket #100; tests/hat_tests.cpp holds this table
// against the ticket's, written there by hand.
//
// The backend is chosen at run time (--hat): `linux`, the Pi's SPI (spidev) and GPIO (the kernel's
// GPIO character device, with the internal pull-up), or `sim`, a simulated HAT the tests drive
// (src/hat_sim.cpp). The rest of the program sees only this interface: the U8g2 callbacks
// (shim/u8x8_hat.cpp) and the Arduino pins (shim/arduino.cpp).
#pragma once

#include <cstddef>
#include <cstdint>
#include <memory>
#include <string>
#include <vector>

namespace hat
{

/// The HAT's pins, in BCM GPIO numbers (= line offsets on the Pi's gpiochip0).
namespace pin
{
// The screen, on SPI0 (4-wire): SCLK and MOSI are the SPI controller's; CS is CE0, driven by spidev.
constexpr int SCLK = 11;
constexpr int MOSI = 10;
constexpr int CS = 8;
constexpr int DC = 24;
constexpr int RST = 25;
// The joystick: active low, to ground, no pull-up on the board (schematic: S1).
constexpr int UP = 6;
constexpr int DOWN = 19;
constexpr int LEFT = 5;
constexpr int RIGHT = 26;
constexpr int PRESS = 13;
// The three keys (manual: KEY1 21, KEY2 20, KEY3 16; the schematic swaps K1 and K3). Free: no
// frame, not requested (ticket #100: they are Cyclops's, for later).
constexpr int KEY1 = 21;
constexpr int KEY2 = 20;
constexpr int KEY3 = 16;
} // namespace pin

/// The HAT's devices on the Pi, fixed by its wiring — no option chooses them (#273).
/// The screen: the HAT wires it to SPI0 with chip select CE0 (pin::CS, GPIO 8), which spidev
/// exposes as bus 0, chip select 0.
constexpr const char *SPI_DEVICE = "/dev/spidev0.0";
/// DC, RST and the joystick: the HAT wires them to the Pi's own GPIO header, lines of its GPIO
/// controller (pinctrl-bcm2835 on the Zero 2 W), the first chip: line offset = BCM GPIO number.
constexpr const char *GPIO_CHIP = "/dev/gpiochip0";

/// No button: OneButton does not read a negative pin (OneButton.cpp:227).
constexpr int NONE = -1;

/// The hand controller's seven buttons, in its order (TeenAstroPad.h:9: Shift, N, S, E, W, F, f),
/// as TeenAstroSHC.ino passes them to setup() (TeenAstroSHC.ino:32-33): the joystick's click is
/// Shift, its directions N, S, E and W in the hand controller's convention (left = E, right = W);
/// F and f, the focuser's, are absent.
constexpr int SHC_PINS[7] = {pin::PRESS, pin::UP, pin::DOWN, pin::LEFT, pin::RIGHT, NONE, NONE};
/// Active low, with the internal pull-up: OneButton(pin, active, active) (TeenAstroPad.cpp:246)
/// takes `true` as « active LOW » and « pull-up on » (OneButton.cpp:38-57, INPUT_PULLUP).
constexpr bool SHC_ACTIVE[7] = {true, true, true, true, true, true, true};

/// A GPIO line the program requests from the kernel.
struct Line
{
    int gpio;
    bool output;
    bool pullUp;
};

/// Every line the program may request, and how: the screen's DC and RST as outputs, the buttons of
/// SHC_PINS as inputs with the pull-up. The linux backend refuses any other line (the UART of the
/// mount, GPIO 14 and 15, among them).
std::vector<Line> lines();

/// What drives the HAT.
class Backend
{
    public:
        virtual ~Backend() = default;
        virtual const char *name() const = 0;

        // The screen. spiOpen() precedes any write; a write is one SPI transfer, with DC held at
        // the level of the last setDc().
        virtual bool spiOpen(uint32_t clockHz, uint8_t mode) = 0;
        virtual void setDc(bool high) = 0;
        virtual void setReset(bool high) = 0;
        virtual void spiWrite(const uint8_t *bytes, std::size_t count) = 0;

        // The buttons: an input line, with or without the pull-up, and its level (HIGH or LOW).
        virtual void inputMode(int gpio, bool pullUp) = 0;
        virtual int read(int gpio) = 0;

        /// The end of a drawn frame (U8g2's sendBuffer, or the last nextPage): the simulated HAT
        /// publishes its screen. `rotation` is U8g2's (0 or 2: SmartController.cpp:70-73).
        virtual void frameDone(int rotation)
        {
            (void)rotation;
        }
        /// Whether the screen's text is recorded (the simulated HAT: src/screen_text.cpp).
        virtual bool recordsText() const
        {
            return false;
        }
        /// A string drawn at (x, y), in draw colour 1 (lit) or 0 (dark on a lit box: the selected line
        /// of a menu).
        virtual void text(int x, int y, int color, const std::string &utf8)
        {
            (void)x;
            (void)y;
            (void)color;
            (void)utf8;
        }
        virtual void frameStart() {}
};

/// The backend in use; set once, before setup().
Backend &backend();
void use(std::unique_ptr<Backend> backend);

/// The Pi's HAT: its screen on SPI_DEVICE, its lines on GPIO_CHIP.
std::unique_ptr<Backend> makeLinux();
/// The same backend on other devices: for tests/hat_tests.cpp only, which drives it on devices
/// that refuse its requests. The program always takes makeLinux(): the HAT's devices are its
/// wiring, not options (#273).
std::unique_ptr<Backend> makeLinuxOn(const char *spiDevice, const char *gpioChip);
/// The simulated HAT, driven by the tests over a TCP connection on 127.0.0.1:`controlPort`.
std::unique_ptr<Backend> makeSim(int controlPort);

} // namespace hat
