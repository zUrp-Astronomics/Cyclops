// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/tests/hat_tests.cpp, the HAT's pin table against the ticket's
// AUTHOR: engineer
// DATE: 2026-10-16 (the failed checks named last: 2026-10-18, #159; the GPIO chip: 2026-10-19, #273)
// STATUS: active
//
// The brochage below is copied by hand from ticket #100 (« Le brochage est celui de la relecture,
// confirmé sur le manuel et le schéma Waveshare »), not from src/hat.h: the test holds the code's
// table (src/hat.h, hat::lines(), what the linux backend requests) against it. No rig, no hardware:
// the hardware backend is compiled on the host and runs with the image ticket.
//
// Then the linux backend itself, on devices that refuse its requests (#392): /dev/null opens, and
// refuses every ioctl. The SPI device's configuration refused: spiOpen() fails, said, the screen dark
// (before #392 it was said and taken for a success); a device that does not open: the same; a GPIO
// chip that refuses its lines: said, and a key reads released. A refused SET_VALUES on a line the
// chip gave cannot be provoked without a GPIO chip: its handling is read in src/hat_linux.cpp.
//
//   hat_tests        exit status 1 if a check fails

#include "hat.h"
#include "journal.h"

#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <sstream>
#include <unistd.h>
#include <set>
#include <string>
#include <vector>

namespace
{

int g_failed = 0;
std::vector<std::string> g_failures;

void check(bool ok, const std::string &what)
{
    std::printf("%s %s\n", ok ? "ok  " : "FAIL", what.c_str());
    if (!ok)
    {
        ++g_failed;
        g_failures.push_back(what);
    }
}

// --- Ticket #100, « Décisions », « L'écran » and « Les touches » -------------------------------
// Écran : SCLK GPIO 11, MOSI GPIO 10, CS GPIO 8 (CE0), DC GPIO 24, RST GPIO 25.
constexpr int BRIEF_SCLK = 11, BRIEF_MOSI = 10, BRIEF_CS = 8, BRIEF_DC = 24, BRIEF_RST = 25;
// Joystick : Haut 6, Bas 19, Gauche 5, Droite 26, Clic 13.
constexpr int BRIEF_UP = 6, BRIEF_DOWN = 19, BRIEF_LEFT = 5, BRIEF_RIGHT = 26, BRIEF_CLICK = 13;
// Touches : 21, 20, 16 — libres, aucune trame.
constexpr int BRIEF_KEYS[3] = {21, 20, 16};
// Rien ne touche GPIO 14/15 (l'UART de la monture).
constexpr int BRIEF_UART[2] = {14, 15};
// Clic du joystick : Shift. Ses quatre directions : N, S, E, O (Gauche = E, Droite = O). F et f : absentes.
// Actives à l'état bas, tirage interne activé.

} // namespace

int main()
{
    using namespace hat;

    check(pin::SCLK == BRIEF_SCLK, "screen SCLK is GPIO 11");
    check(pin::MOSI == BRIEF_MOSI, "screen MOSI is GPIO 10");
    check(pin::CS == BRIEF_CS, "screen CS is GPIO 8");
    check(std::string(SPI_DEVICE) == "/dev/spidev0.0", "the screen is on SPI0 CE0 (/dev/spidev0.0): CE0 is GPIO 8");
    check(std::string(GPIO_CHIP) == "/dev/gpiochip0", "the lines are the Pi's first GPIO chip (/dev/gpiochip0)");
    check(pin::DC == BRIEF_DC, "screen DC is GPIO 24");
    check(pin::RST == BRIEF_RST, "screen RST is GPIO 25");
    check(pin::UP == BRIEF_UP && pin::DOWN == BRIEF_DOWN && pin::LEFT == BRIEF_LEFT && pin::RIGHT == BRIEF_RIGHT &&
          pin::PRESS == BRIEF_CLICK, "joystick: up 6, down 19, left 5, right 26, click 13");
    check(pin::KEY1 == BRIEF_KEYS[0] && pin::KEY2 == BRIEF_KEYS[1] && pin::KEY3 == BRIEF_KEYS[2], "keys 21, 20, 16");

    // The hand controller's buttons (TeenAstroPad.h: Shift, N, S, E, W, F, f).
    check(SHC_PINS[0] == BRIEF_CLICK, "Shift is the joystick's click");
    check(SHC_PINS[1] == BRIEF_UP, "N is the joystick's up");
    check(SHC_PINS[2] == BRIEF_DOWN, "S is the joystick's down");
    check(SHC_PINS[3] == BRIEF_LEFT, "E is the joystick's left (the hand controller's convention)");
    check(SHC_PINS[4] == BRIEF_RIGHT, "W is the joystick's right");
    check(SHC_PINS[5] == NONE && SHC_PINS[6] == NONE, "F and f are absent");
    bool allActiveLow = true;
    for (int k = 0; k < 7; ++k)
        allActiveLow = allActiveLow && SHC_ACTIVE[k];
    check(allActiveLow, "every button active low, with the internal pull-up (OneButton(pin, true, true))");

    // What the linux backend requests: exactly the screen's DC and RST as outputs, the joystick's five
    // lines as inputs with the pull-up; not the three keys; never the UART.
    std::set<int> outputs, pulledInputs, others;
    for (const auto &line : lines())
    {
        if (line.output && !line.pullUp)
            outputs.insert(line.gpio);
        else if (!line.output && line.pullUp)
            pulledInputs.insert(line.gpio);
        else
            others.insert(line.gpio);
    }
    check(outputs == std::set<int>({BRIEF_DC, BRIEF_RST}), "outputs requested: DC 24 and RST 25, nothing else");
    check(pulledInputs == std::set<int>({BRIEF_UP, BRIEF_DOWN, BRIEF_LEFT, BRIEF_RIGHT, BRIEF_CLICK}),
          "inputs requested, with the pull-up: 5, 6, 13, 19, 26, nothing else");
    check(others.empty(), "no line requested otherwise (input without pull-up, output with one)");
    bool keysFree = true, uartFree = true;
    for (const auto &line : lines())
    {
        for (int k : BRIEF_KEYS)
            keysFree = keysFree && line.gpio != k;
        for (int u : BRIEF_UART)
            uartFree = uartFree && line.gpio != u;
    }
    check(keysFree, "the three keys are not requested (free)");
    check(uartFree, "GPIO 14 and 15 (the mount's UART) are not requested");
    const int all[] = {pin::SCLK, pin::MOSI, pin::CS, pin::DC, pin::RST, pin::UP, pin::DOWN, pin::LEFT, pin::RIGHT,
                       pin::PRESS, pin::KEY1, pin::KEY2, pin::KEY3
                      };
    bool noUart = true;
    for (int p : all)
        noUart = noUart && p != BRIEF_UART[0] && p != BRIEF_UART[1];
    check(noUart, "no pin of the HAT is GPIO 14 or 15");

    // --- The linux backend on devices that refuse (#392) ---------------------------------------
    // Its journal, the standard error, into a file the test reads.
    char journalPath[] = "/tmp/shc-hat-journal-XXXXXX";
    const int journalFd = mkstemp(journalPath);
    const int savedErr = dup(2);
    dup2(journalFd, 2);
    journal::start();
    auto refusing = makeLinuxOn("/dev/null", "/dev/null");
    const bool openedRefusing = refusing->spiOpen(4000000, 0);
    const uint8_t bytes[2] = {0xae, 0xaf};
    refusing->spiWrite(bytes, sizeof(bytes));
    refusing->setDc(true);
    refusing->inputMode(pin::UP, true);
    const int up = refusing->read(pin::UP);
    auto missing = makeLinuxOn("/nonexistent/spidev0.0", "/nonexistent/gpiochip0");
    const bool openedMissing = missing->spiOpen(4000000, 0);
    journal::flush(2000);
    dup2(savedErr, 2);
    ::close(savedErr);
    ::close(journalFd);
    std::stringstream read;
    read << std::ifstream(journalPath).rdbuf();
    const std::string said = read.str();
    std::remove(journalPath);
    auto says = [&](const std::string &fragment)
    {
        return said.find(fragment) != std::string::npos;
    };
    check(!openedRefusing, "an SPI device that refuses its configuration: spiOpen() fails");
    check(says("shc: hat: cannot configure /dev/null (its mode, SPI mode 0, 4000000 Hz)") &&
          says("the screen stays dark"), "its configuration refused is said, the screen dark");
    check(!says("screen on /dev/null"), "the screen is not said on");
    check(!openedMissing && says("shc: hat: cannot open /nonexistent/spidev0.0") &&
          says("the screen stays dark"), "an SPI device that does not open: spiOpen() fails, said");
    check(says("shc: hat: requesting GPIO 24 on /dev/null") && says("shc: hat: requesting GPIO 6 on /dev/null"),
          "a GPIO chip that refuses its lines: said");
    check(up == 1, "a key whose line was refused reads released");
    if (g_failed > 0)
        std::printf("the backend's journal:\n%s", said.c_str());

    std::printf("%d failed\n", g_failed);
    // The failed checks again, last: the end of a log names them (#159).
    for (const auto &what : g_failures)
        std::printf("FAILED hat_tests %s\n", what.c_str());
    return g_failed == 0 ? 0 : 1;
}
