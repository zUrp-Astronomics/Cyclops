// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/main.cpp, the entry of the TeenAstro hand controller on Linux
// AUTHOR: engineer
// DATE: 2026-10-16 (the UART line, the restart when the main unit is not identified: 2026-10-16, #109; the HAT's devices, constants, no option: 2026-10-19, #273)
// STATUS: active
//
// What TeenAstroSHC.ino does on the board, and nothing more (TeenAstroSHC.ino:32-68):
//   - one LX200Client, one SmartHandController, one TeenAstroMountStatus; the client given to the
//     status, to the (stubbed) wifi and to the controller;
//   - setup() with the version, the seven buttons' pins and levels (here the HAT's: src/hat.h), the
//     line's rate (57 600, the rate the UART line opens at; unused on the relay) and the screen
//     model: the .ino reads it on an analog pin (A_SCREEN); the HAT's is an SH1106, with one
//     submodel, as the .ino passes OLED_SH1106 and 1;
//   - then update() forever, as loop().
// One thing more, for a supervisor's sake: when setup() has not identified the main unit — it
// gives up after ten attempts (SmartController.cpp:101-113: about 5 s with upstream's delays) and
// returns without pages, and the board's hand controller then stays without them until it is
// powered again — the program logs it and restarts itself (program::restart, as ESP.reset()):
// setup() runs again, until the main unit answers. A mount switched on after the hand controller
// is thus taken at the next setup().
// It does not push the time nor the site to the mount: the board's hand controller does not
// (TeenAstroSHC.ino:40-63), and Cyclops reads the date, the time and the site and never writes
// them (7_Docs/contrat-teenastro.md, H7). Upstream's emulator entry does push the PC's time
// (TeenAstroEmulator/emu/shc_emu.cpp:887-899): it is not taken.
//
// The line (src/line.h) is the liaison's relay (src/relay_link.h, --relay, the default), or the
// board's hand-controller port on a serial device (src/serial_link.h, --serial: the Pi's UART), as on
// the hand controller's own board. The delays of the hand controller's LX200Client are the build's:
// the instance's by the constructor (SHC_TIMEOUT_MS), :GXAS#'s by the build (LX200_GXAS_TIMEOUT,
// patches/0002). `make` sets them for the relay, above the longest wait a frame can meet behind the
// liaison's traffic, measured at the board's speed (README, « Delays »); `make serial`, for the
// UART, sets upstream's own, those of the board's hand controller (30 ms, 80 ms for :GXAS#).
// The HAT's devices are not options: they are its wiring on the Pi (src/hat.h, SPI_DEVICE and
// GPIO_CHIP), and nothing ever asked for others (#273).
//
//   shc_cyclops_teenastro [--relay HOST:PORT | --serial DEVICE] [--eeprom FILE] [--hat linux|sim]
//                         [--sim-control PORT]
//   shc_cyclops_teenastro --print-config
// --relay: the liaison's relay, 127.0.0.1:4031 by default; HOST an IPv4 address, never a name (no
// resolver to wait for: src/relay_link.h). The numbers of the command line and of the environment
// are read whole and in range (src/numbers.h): PORT 1 to 65535, the same for --sim-control's;
// CYCLOPS_SHC_RESTARTS, which the program passes to itself across its restarts, 0 to INT_MAX, any
// other value said and taken as 0.

#include "hat.h"
#include "journal.h"
#include "numbers.h"
#include "program.h"
#include "relay_link.h"
#include "serial_link.h"

#include <EEPROM.h>
#include <SmartController.h>
#include <TeenAstroMountStatus.h>
#include <TeenAstroWifi.h>

#include <cerrno>
#include <climits>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <unistd.h>
#include <vector>

#ifndef SHC_TIMEOUT_MS
#error "SHC_TIMEOUT_MS (the hand controller's delay, ms) comes from the Makefile"
#endif

// The hand controller's globals, as the .ino defines them (TeenAstroSHC.ino:32-38).
const char SHCVersion[] = SHCFirmwareVersionMajor "." SHCFirmwareVersionMinor "." SHCFirmwareVersionPatch;
SmartHandController HdCrtlr;
TeenAstroMountStatus ta_MountStatus;

namespace
{

/// The line's rate the .ino passes (SmartConfig.h, SERIAL_BAUD of the D1 mini): the UART's.
constexpr int SERIAL_BAUD = 57600;

Line *g_link = nullptr;
std::vector<std::string> g_argv;

void usage()
{
    journal::err("usage: shc_cyclops_teenastro [--relay HOST:PORT | --serial DEVICE] [--eeprom FILE]\n"
                 "                             [--hat linux|sim] [--sim-control PORT]\n"
                 "       shc_cyclops_teenastro --print-config\n"
                 "  --relay: the liaison's relay, 127.0.0.1:4031 by default (HOST: an IPv4 address)");
}

/// The exit status `status`, the journal's last lines given journal::EXIT_FLUSH_MS at most: a
/// journal dead or held changes neither the status nor when it comes.
int exiting(int status)
{
    journal::flush(journal::EXIT_FLUSH_MS);
    return status;
}

void printConfig()
{
    std::printf("version %s\n", SHCVersion);
    std::printf("upstream efe66bd9cc2c692418b5557efcceeed80137e894\n");
    std::printf("timeout_ms %d\n", (int)SHC_TIMEOUT_MS);
    std::printf("gxas_timeout_ms %d\n", (int)LX200_GXAS_TIMEOUT);
    std::printf("serial_baud %d\n", SERIAL_BAUD);
    std::printf("spi %s\n", hat::SPI_DEVICE);
    std::printf("gpiochip %s\n", hat::GPIO_CHIP);
    std::printf("pin SCLK %d\npin MOSI %d\npin CS %d\npin DC %d\npin RST %d\n", hat::pin::SCLK, hat::pin::MOSI,
                hat::pin::CS, hat::pin::DC, hat::pin::RST);
    std::printf("pin UP %d\npin DOWN %d\npin LEFT %d\npin RIGHT %d\npin PRESS %d\n", hat::pin::UP, hat::pin::DOWN,
                hat::pin::LEFT, hat::pin::RIGHT, hat::pin::PRESS);
    std::printf("pin KEY1 %d\npin KEY2 %d\npin KEY3 %d\n", hat::pin::KEY1, hat::pin::KEY2, hat::pin::KEY3);
    static const char *names[7] = {"Shift", "N", "S", "E", "W", "F", "f"};
    for (int k = 0; k < 7; ++k)
        std::printf("button %s %d %s\n", names[k], hat::SHC_PINS[k], hat::SHC_ACTIVE[k] ? "active-low-pullup" : "active-high");
    for (const auto &line : hat::lines())
        std::printf("line %d %s%s\n", line.gpio, line.output ? "output" : "input", line.pullUp ? " pull-up" : "");
}

/// A TCP port, 1 to 65535, written whole.
bool portOf(const char *text, int &port)
{
    long value = 0;
    if (!numbers::parse(text, 1, 65535, value))
        return false;
    port = static_cast<int>(value);
    return true;
}

bool splitHostPort(const std::string &s, std::string &host, int &port)
{
    const std::size_t colon = s.rfind(':');
    if (colon == std::string::npos)
        return false;
    host = s.substr(0, colon);
    return RelayLink::validAddress(host) && portOf(s.c_str() + colon + 1, port);
}

} // namespace

namespace program
{

Line *link()
{
    return g_link;
}

int restarts()
{
    // Read once: the environment does not change before the exec, and a bad value is said once.
    static const int n = []
    {
        const char *r = std::getenv("CYCLOPS_SHC_RESTARTS");
        long value = 0;
        if (r != nullptr && !numbers::parse(r, 0, INT_MAX, value))
        {
            journal::err("shc: CYCLOPS_SHC_RESTARTS=%.32s is not a count from 0 to %d: taken as 0", r, INT_MAX);
            value = 0;
        }
        return static_cast<int>(value);
    }();
    return n;
}

void restart(const char *why)
{
    const int n = restarts() < INT_MAX ? restarts() + 1 : INT_MAX;
    journal::out("shc: restart %d: %s; main unit responding: %s; the EEPROM keeps what was committed; neither "
                 "time nor site is pushed",
                 n, why, !ta_MountStatus.hasInfoV() ? "no (not identified)" :
                 ta_MountStatus.notResponding() ? "no (more than 4 failures)" : "yes");
    // The lines queued leave before the exec ends the writer, unless the journal holds them.
    journal::flush(journal::EXIT_FLUSH_MS);
    const std::string count = std::to_string(n);
    setenv("CYCLOPS_SHC_RESTARTS", count.c_str(), 1);
    std::vector<char *> args;
    for (auto &a : g_argv)
        args.push_back(const_cast<char *>(a.c_str()));
    args.push_back(nullptr);
    execv("/proc/self/exe", args.data());
    journal::err("shc: restart: exec failed (%s); exiting for the supervisor", std::strerror(errno));
    std::_Exit(exiting(75));
}

} // namespace program

int main(int argc, char **argv)
{
    // The journal first: every line of the program goes through it, and none can kill or hold it
    // (journal.h). --print-config's answer, the only output that is not the journal, is on stdout,
    // line-buffered.
    journal::start();
    setvbuf(stdout, nullptr, _IOLBF, 0);
    for (int i = 0; i < argc; ++i)
        g_argv.push_back(argv[i]);

    // The liaison's relay, where the product's image starts it (cyclops-liaison's DEFAULT_RELAY).
    std::string relay = "127.0.0.1:4031";
    std::string serial;
    bool relayGiven = false;
    std::string eeprom = "shc-eeprom.bin";
    std::string hatName = "linux";
    int simControl = 0;
    for (int i = 1; i < argc; ++i)
    {
        const std::string a = argv[i];
        auto value = [&](std::string &out)
        {
            if (i + 1 >= argc)
            {
                usage();
                std::exit(exiting(2));
            }
            out = argv[++i];
        };
        if (a == "--print-config")
        {
            printConfig();
            return 0;
        }
        else if (a == "--relay")
        {
            value(relay);
            relayGiven = true;
        }
        else if (a == "--serial")
            value(serial);
        else if (a == "--eeprom")
            value(eeprom);
        else if (a == "--hat")
            value(hatName);
        else if (a == "--sim-control")
        {
            std::string v;
            value(v);
            if (!portOf(v.c_str(), simControl))
            {
                journal::err("shc: --sim-control %s: expected a port, 1 to 65535", v.c_str());
                return exiting(2);
            }
        }
        else
        {
            usage();
            return exiting(2);
        }
    }
    if (relayGiven && !serial.empty())
    {
        journal::err("shc: --relay or --serial, not both: one line to the main unit");
        return exiting(2);
    }
    std::string host;
    int port = 0;
    if (serial.empty() && !splitHostPort(relay, host, port))
    {
        journal::err("shc: --relay %s: expected HOST:PORT, HOST an IPv4 address, PORT 1 to 65535", relay.c_str());
        return exiting(2);
    }
    if (hatName == "linux")
        hat::use(hat::makeLinux());
    else if (hatName == "sim" && simControl > 0)
        hat::use(hat::makeSim(simControl));
    else
    {
        journal::err("shc: --hat linux, or --hat sim with --sim-control PORT");
        return exiting(2);
    }
    EEPROM.setPath(eeprom);

    const std::string line = serial.empty() ? "relay " + relay : "serial " + serial + " at " +
                             std::to_string(SERIAL_BAUD) + " bauds";
    journal::out("shc: TeenAstro SHC %s (TeenAstro efe66bd) on Linux: HAT %s, line %s, EEPROM %s, delays %d ms "
                 "and %d ms for :GXAS#, restarts so far %d",
                 SHCVersion, hat::backend().name(), line.c_str(), eeprom.c_str(), (int)SHC_TIMEOUT_MS,
                 (int)LX200_GXAS_TIMEOUT, program::restarts());

    if (serial.empty())
        g_link = new RelayLink(host, port);
    else
        g_link = new SerialLink(serial, SERIAL_BAUD);
    static LX200Client lx200(*g_link, SHC_TIMEOUT_MS);

    // TeenAstroSHC.ino:40-61, the D1 mini's branch with the HAT's screen.
    ta_MountStatus.setClient(lx200);
    TeenAstroWifi::setClient(lx200);
    HdCrtlr.setClient(lx200);
    HdCrtlr.setup(SHCVersion, hat::SHC_PINS, hat::SHC_ACTIVE, SERIAL_BAUD, SmartHandController::OLED_SH1106, 1);
    // setup() gave up identifying the main unit (SmartController.cpp:101-113): without pages, the
    // board's hand controller would wait to be powered again. Restarted instead, until it answers.
    if (!ta_MountStatus.hasInfoV())
    {
        journal::out("shc: the main unit was not identified (setup(): ten attempts, no reply to :GVP#…:GVb#) on "
                     "the line %s", line.c_str());
        program::restart("the main unit not identified by setup()");
    }
    journal::out("shc: setup done");

    // TeenAstroSHC.ino:65-68.
    for (;;)
        HdCrtlr.update();
}
