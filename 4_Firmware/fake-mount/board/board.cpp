/*
 * SOURCE: cyclops — 4_Firmware/fake-mount/board/board.cpp, the TeenAstro main board as a host program
 * AUTHOR: engineer
 * DATE: 2026-10-15 (TeenAstro 1.6.12, dbf2e36: 2026-10-18, #205; the motors' steps: 2026-10-21, #239;
 *       TeenAstro's patches 0004 and 0005: 2026-10-23, #329)
 * STATUS: active
 *
 * The firmware of the TeenAstro main board (../upstream/, TeenAstro 1.6.12 at commit dbf2e36, plus
 * the patches of ../patches/: TeenAstro's 0004 and 0005, which make Cyclops's target board, and
 * Cyclops's XEEPROM fix; ../README.md, « What makes it the board »), compiled for the host as one translation unit over the shim of ./shim/, and driven
 * by the Rust harness of this crate (../src/lib.rs) through stdin and stdout.
 *
 * The build is the board's, not the upstream emulator's: EMU_MAINUNIT is NOT defined, so the
 * firmware takes its own paths — Serial (USB) and Serial1 (hand-controller port) as on the board,
 * the board's default site, no Wi-Fi port, no 180 s cap in the goto horizon. Only NATIVE_HAL_BUILD
 * is defined, and nothing in the firmware reads it.
 *
 * Time is virtual (shim/sim.h). Three kinds of events move it, in time order:
 * - the interrupt timers of the firmware (shim/IntervalTimer.h);
 * - the bytes the harness delivers to a port, each at the virtual instant it ends on the line;
 * - the main loop, `application.loop()`, once every `--loop-us` microseconds of virtual time,
 *   unless the harness holds it. An iteration takes no virtual time, save the firmware's own waits
 *   (`delay`, `delayMicroseconds`), during which the interrupts run and the loop does not.
 * The GNSS receiver's bytes (shim/GnssReceiver.h) reach the GNSS port with the interrupt timers,
 * up to each instant the clock reaches, in the firmware's waits as well.
 * Power-on runs `application.setup()` at once; its waits (about 3.5 s, Application.cpp:33-37,
 * 69-75, 128, 141) pass in virtual time before the first request is read.
 *
 * Protocol. One request per line on stdin; times are integer nanoseconds of board time, since
 * power-on.
 *   rx <port> <t> <hex>   the bytes <hex> reach port <port> (0 USB, 1 SHC) at <t>. No reply.
 *   run <t> [stop]        run the board up to <t>; with `stop`, only until the first event (a
 *                         loop iteration, a byte delivered) after which the firmware has written
 *                         something. Reply: zero or more lines
 *                           tx <port> <t> <hex>   bytes the firmware wrote on <port> at <t>
 *                         then `at <now>`, or `reboot <t> <rtc>` if the firmware rebooted the
 *                         board, <t> being the end of its reboot and <rtc> the real-time clock
 *                         then (as for `rtc`): the process then ends. Before `reboot`, the
 *                         reply of `steps 0` and of `steps 1`: the steps of the life that ends.
 *   hold <t>              the main loop does not run before <t>. Reply: `ok`.
 *   rtc                   Reply: `rtc <microseconds since the Unix epoch>`, the real-time clock.
 *   steps <axis>          hands over the step changes of motor <axis> (0 axis 1, 1 axis 2) kept
 *                         since the last time (shim/sim.h), and forgets them. Reply: if the ring
 *                         dropped some since the last time, first
 *                           gap <axis> <t> <count>    the last change dropped: its board time, the
 *                                                     motor's signed count after it
 *                         then zero or more, oldest first,
 *                           step <axis> <t> <count>   a step at board time <t>, the count after it
 *                         then `steps <axis> <count> <lost>`: the count now, and how many changes
 *                         the ring dropped since the last time (the oldest ones).
 *   gnss <spec>           sets the GNSS receiver from now on (shim/GnssReceiver.h). Reply: `ok`.
 *                         <spec> is `<mode> <utc0> <lat> <lon> <alt> <hdop>`: mode 0 absent,
 *                         1 without a fix, 2 with a fix; utc0 its UTC at board time 0, in
 *                         microseconds since the Unix epoch; latitude and longitude in degrees,
 *                         north and east positive; altitude in metres; HDOP.
 *   quit                  Reply: `bye`; the process ends.
 * At power-on, before any request: the tx lines of setup, if any, then `boot <now>`.
 * The EEPROM file is rewritten after every request that changed the EEPROM, and before the
 * process ends. Replies go to the original stdout; anything the firmware or the shim prints with
 * printf goes to stderr.
 *
 * Arguments: --eeprom <file> (required; missing, the EEPROM is erased, all 0xFF), --rtc-us <n>
 * (the real-time clock at power-on), --loop-us <p> (default 100), --shc-rx-capacity <n> (default
 * 63, shim/arduino.h), --gnss <spec> (the GNSS receiver at power-on, as the request; default
 * absent), --step-history <n> (how many step changes each motor keeps between two `steps`, at
 * least 1; default 65536).
 */

#include <cerrno>
#include <cinttypes>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <string>
#include <unistd.h>

/* ---- The shim: what the board's hardware and Teensyduino core provide ---- */
#include "arduino.h"
#include "EEPROM.h"
#include "TimeLib.h"
#include "Teensy3Clock.h"
#include "IntervalTimer.h"
#include "SPI.h"
#include "Encoder.h"
#include "TMC26XStepper.h"
#include "TMCStepper.h"
#include "TinyGPS++.h"
#include "GnssReceiver.h"

/* ---- The firmware ---- */
#include "Command.h"
#include "Application.h"
#include "XEEPROM.hpp"
#include "EEPROM_address.h"

/* Libraries of the board: coordinates and maths, the command definitions. */
#include "libraries/TeenAstroLA3/TeenAstroLA3.cpp"
#include "libraries/TeenAstroCoord/TeenAstroCoord_EQ.cpp"
#include "libraries/TeenAstroCoord/TeenAstroCoord_HO.cpp"
#include "libraries/TeenAstroCoord/TeenAstroCoord_IN.cpp"
#include "libraries/TeenAstroCoord/TeenAstroCoord_LO.cpp"
#include "libraries/TeenAstroCoordConv/TeenAstroCoordConv.cpp"
#include "libraries/TeenAstroMath/src/TeenAstroMath.cpp"
/* In one translation unit, the file-static atoi2() of CommandCodec.cpp meets the one of
 * TeenAstroMath.cpp: renamed here, as the upstream emulator does (emu_mainunit_main.cpp). */
#define atoi2 _codec_atoi2
#include "libraries/TeenAstroCommandDef/src/CommandCodec.cpp"
#undef atoi2

/* The main unit. TeenAstroMainUnit.cpp is not compiled: it holds setup(), loop() and reboot(),
 * which this file provides (setup and loop call `application`, as there; reboot below). */
#include "TeenAstroMainUnit/Application.cpp"
#include "TeenAstroMainUnit/Command.cpp"
#include "TeenAstroMainUnit/CommandSerial.cpp"
#include "TeenAstroMainUnit/Command_A.cpp"
#include "TeenAstroMainUnit/Command_ACK.cpp"
#include "TeenAstroMainUnit/Command_B.cpp"
#include "TeenAstroMainUnit/Command_C.cpp"
#include "TeenAstroMainUnit/Command_D.cpp"
#include "TeenAstroMainUnit/Command_dollar.cpp"
#include "TeenAstroMainUnit/Command_E.cpp"
#include "TeenAstroMainUnit/Command_Focuser.cpp"
#include "TeenAstroMainUnit/Command_G.cpp"
#include "TeenAstroMainUnit/Command_GNSS.cpp"
/* The file-static helpers of Command_GX.cpp meet those of Command_G.cpp: renamed, as upstream. */
#define PrintAtitude _GX_PrintAtitude
#define PrintAzimuth _GX_PrintAzimuth
#define PrintDec     _GX_PrintDec
#define PrintRa      _GX_PrintRa
#include "TeenAstroMainUnit/Command_GX.cpp"
#undef PrintAtitude
#undef PrintAzimuth
#undef PrintDec
#undef PrintRa
#include "TeenAstroMainUnit/Command_h.cpp"
#include "TeenAstroMainUnit/Command_M.cpp"
#include "TeenAstroMainUnit/Command_others.cpp"
#include "TeenAstroMainUnit/Command_Q.cpp"
#include "TeenAstroMainUnit/Command_R.cpp"
#include "TeenAstroMainUnit/Command_S.cpp"
#include "TeenAstroMainUnit/Command_SX.cpp"
#include "TeenAstroMainUnit/Command_T.cpp"
#include "TeenAstroMainUnit/Command_U.cpp"
#include "TeenAstroMainUnit/Command_W.cpp"
#include "TeenAstroMainUnit/EEPROM.cpp"
#include "TeenAstroMainUnit/Mount.cpp"
#include "TeenAstroMainUnit/MountAxes.cpp"
#include "TeenAstroMainUnit/MountAxisLimitManager.cpp"
#include "TeenAstroMainUnit/MountGotoSync.cpp"
#include "TeenAstroMainUnit/MountGuiding.cpp"
#include "TeenAstroMainUnit/MountLimits.cpp"
#include "TeenAstroMainUnit/MountMove.cpp"
#include "TeenAstroMainUnit/MountMoveTo.cpp"
#include "TeenAstroMainUnit/MountParkHomeController.cpp"
#include "TeenAstroMainUnit/MountQueriesTracking.cpp"
#include "TeenAstroMainUnit/MountST4.cpp"
/* Created by patches/0004-tracking-offset-lease.patch; the upstream emulator's translation unit
 * includes it at the same place (the patch's hunk of emu_mainunit_main.cpp). */
#include "TeenAstroMainUnit/MountTrackingLease.cpp"
#include "TeenAstroMainUnit/PushTo.cpp"
#include "TeenAstroMainUnit/Timer.cpp"
#include "TeenAstroMainUnit/ValueToString.cpp"

/* ------------------------------------------------------------------------------------------ */
/*  The harness side                                                                           */
/* ------------------------------------------------------------------------------------------ */
namespace host {

static FILE* proto = nullptr;           /* the original stdout */
static std::string eeprom_path;
static double loop_period_us = 100.0;
static double loop_next_us = 0.0;
static double hold_until_us = 0.0;

struct Arrival {
  double t_us;
  uint8_t byte;
};
static std::deque<Arrival> arrivals[2]; /* per port, in time order */

[[noreturn]] static void die(const char* what, const char* detail)
{
  fprintf(stderr, "teenastro-board: %s%s%s\n", what, detail ? ": " : "", detail ? detail : "");
  exit(2);
}

static long long ns_of(double us) { return llround(us * 1000.0); }
static double us_of(long long ns) { return (double)ns / 1000.0; }

static void eeprom_load()
{
  memset(sim::eeprom, 0xFF, sizeof sim::eeprom);
  FILE* f = fopen(eeprom_path.c_str(), "rb");
  if (!f)
  {
    if (errno != ENOENT) die("cannot read the EEPROM file", strerror(errno));
    return;
  }
  size_t n = fread(sim::eeprom, 1, sizeof sim::eeprom, f);
  fclose(f);
  if (n != sizeof sim::eeprom) die("the EEPROM file is not 2048 bytes", eeprom_path.c_str());
}

static void eeprom_save()
{
  if (!sim::eeprom_dirty) return;
  std::string tmp = eeprom_path + ".tmp";
  FILE* f = fopen(tmp.c_str(), "wb");
  if (!f) die("cannot write the EEPROM file", strerror(errno));
  if (fwrite(sim::eeprom, 1, sizeof sim::eeprom, f) != sizeof sim::eeprom || fclose(f) != 0)
    die("cannot write the EEPROM file", strerror(errno));
  if (rename(tmp.c_str(), eeprom_path.c_str()) != 0) die("cannot write the EEPROM file", strerror(errno));
  sim::eeprom_dirty = false;
}

/* Hands the bytes written since the last request to the harness, one line per run of bytes
 * written on the same port at the same instant. */
static void flush_tx()
{
  size_t i = 0;
  while (i < sim::tx_log.size())
  {
    const sim::TxByte& first = sim::tx_log[i];
    fprintf(proto, "tx %d %lld ", first.port, ns_of(first.t_us));
    size_t j = i;
    while (j < sim::tx_log.size() && sim::tx_log[j].port == first.port && sim::tx_log[j].t_us == first.t_us)
      fprintf(proto, "%02x", sim::tx_log[j++].byte);
    fputc('\n', proto);
    i = j;
  }
  sim::tx_log.clear();
}

static SerialPort& port_object(int port) { return port == sim::PORT_USB ? Serial : Serial1; }

/* Hands over the step changes motor `axis` kept since the last time, and forgets them. */
static void flush_steps(int axis)
{
  sim::Motor& m = sim::motors[axis];
  if (m.lost) fprintf(proto, "gap %d %lld %lld\n", axis, ns_of(m.dropped.t_us), m.dropped.count);
  for (const sim::StepChange& c : m.kept)
    fprintf(proto, "step %d %lld %lld\n", axis, ns_of(c.t_us), c.count);
  fprintf(proto, "steps %d %lld %llu\n", axis, m.count, m.lost);
  m.kept.clear();
  m.lost = 0;
}

/* Runs the board up to `t_end`: interrupts, arrivals and loop iterations, in time order. With
 * `stop_on_tx`, stops after the first event that left bytes to hand over. */
static void run_until(double t_end, bool stop_on_tx)
{
  sim::horizon_us = t_end;
  for (;;)
  {
    int rx_port = -1;
    double t_rx = 0;
    for (int p = 0; p < 2; p++)
      if (!arrivals[p].empty() && (rx_port < 0 || arrivals[p].front().t_us < t_rx))
      {
        rx_port = p;
        t_rx = arrivals[p].front().t_us;
      }
    double t_loop = loop_next_us > hold_until_us ? loop_next_us : hold_until_us;
    bool rx_first = rx_port >= 0 && t_rx <= t_loop;
    double t_event = rx_first ? t_rx : t_loop;
    if (t_event > t_end) break;
    sim::run_isrs_until(t_event);
    if (rx_first)
    {
      Arrival a = arrivals[rx_port].front();
      arrivals[rx_port].pop_front();
      SerialPort& port = port_object(rx_port);
      /* A byte that ended on the line before the port was opened was lost by the closed UART. */
      if (port.always_open || a.t_us >= port.opened_at_us) port.deliver(a.byte);
    }
    else
    {
      application.loop();
      loop_next_us = sim::now_us + loop_period_us;
    }
    if (stop_on_tx && !sim::tx_log.empty()) return;
  }
  sim::run_isrs_until(t_end);
}

/* `<mode> <utc0> <lat> <lon> <alt> <hdop>`: sets the GNSS receiver from board time `now_us`. */
static void set_gnss(const char* spec, const char* line)
{
  int mode = 0;
  double utc0 = 0, lat = 0, lon = 0, alt = 0, hdop = 0;
  if (sscanf(spec, " %d %lf %lf %lf %lf %lf", &mode, &utc0, &lat, &lon, &alt, &hdop) != 6 || mode < 0 || mode > 2)
    die("bad GNSS receiver", line);
  gnss::configure(mode, utc0, lat, lon, alt, hdop, sim::now_us);
}

static int hex_value(char c)
{
  if (c >= '0' && c <= '9') return c - '0';
  if (c >= 'a' && c <= 'f') return c - 'a' + 10;
  if (c >= 'A' && c <= 'F') return c - 'A' + 10;
  return -1;
}

static void serve()
{
  char* line = nullptr;
  size_t cap = 0;
  ssize_t len;
  while ((len = getline(&line, &cap, stdin)) >= 0)
  {
    while (len > 0 && (line[len - 1] == '\n' || line[len - 1] == '\r')) line[--len] = 0;
    char verb[8] = {0};
    int port = 0;
    long long t = 0;
    int used = 0;
    if (sscanf(line, "%7s%n", verb, &used) != 1) die("empty request", nullptr);
    const char* rest = line + used;
    if (strcmp(verb, "rx") == 0)
    {
      int n = 0;
      if (sscanf(rest, " %d %lld %n", &port, &t, &n) != 2 || (port != 0 && port != 1)) die("bad request", line);
      const char* hex = rest + n;
      double t_us = us_of(t);
      if (!arrivals[port].empty() && arrivals[port].back().t_us > t_us) die("arrivals out of order", line);
      for (const char* h = hex; h[0] && h[1]; h += 2)
      {
        int hi = hex_value(h[0]), lo = hex_value(h[1]);
        if (hi < 0 || lo < 0) die("bad hex", line);
        arrivals[port].push_back(Arrival{t_us, (uint8_t)(hi * 16 + lo)});
      }
    }
    else if (strcmp(verb, "run") == 0)
    {
      char mode[8] = {0};
      int fields = sscanf(rest, " %lld %7s", &t, mode);
      if (fields < 1 || (fields == 2 && strcmp(mode, "stop") != 0)) die("bad request", line);
      run_until(us_of(t), fields == 2);
      flush_tx();
      eeprom_save();
      fprintf(proto, "at %lld\n", ns_of(sim::now_us));
    }
    else if (strcmp(verb, "hold") == 0)
    {
      if (sscanf(rest, " %lld", &t) != 1) die("bad request", line);
      hold_until_us = us_of(t);
      fprintf(proto, "ok\n");
    }
    else if (strcmp(verb, "gnss") == 0)
    {
      set_gnss(rest, line);
      fprintf(proto, "ok\n");
    }
    else if (strcmp(verb, "steps") == 0)
    {
      int axis = -1;
      if (sscanf(rest, " %d", &axis) != 1 || (axis != 0 && axis != 1)) die("bad request", line);
      flush_steps(axis);
    }
    else if (strcmp(verb, "rtc") == 0)
    {
      fprintf(proto, "rtc %.0f\n", sim::rtc_now_us());
    }
    else if (strcmp(verb, "quit") == 0)
    {
      eeprom_save();
      fprintf(proto, "bye\n");
      fflush(proto);
      exit(0);
    }
    else
    {
      die("unknown request", line);
    }
    fflush(proto);
  }
  /* The harness went away: the board loses power. */
  eeprom_save();
  exit(0);
}

}  // namespace host

/* The board's reboot (TeenAstroMainUnit.cpp:32-45): close the ports, wait one second, restart.
 * The restart is the harness's: the process ends, and the harness powers a new one on with the
 * same EEPROM. */
void reboot()
{
  Serial.end();
  Serial1.end();
  Focus_Serial.end();
  GNSS_Serial.end();
  delay(1000);
  host::flush_tx();
  host::eeprom_save();
  host::flush_steps(0);
  host::flush_steps(1);
  fprintf(host::proto, "reboot %lld %.0f\n", host::ns_of(sim::now_us), sim::rtc_now_us());
  fflush(host::proto);
  exit(0);
}

int main(int argc, char** argv)
{
  /* Replies keep the original stdout; whatever else is printed goes to stderr. */
  int fd = dup(1);
  if (fd < 0 || dup2(2, 1) < 0) host::die("cannot set up the reply channel", strerror(errno));
  host::proto = fdopen(fd, "w");
  if (!host::proto) host::die("cannot set up the reply channel", strerror(errno));

  for (int i = 1; i < argc; i++)
  {
    std::string a = argv[i];
    if (i + 1 >= argc) host::die("missing value for", argv[i]);
    const char* v = argv[++i];
    if (a == "--eeprom") host::eeprom_path = v;
    else if (a == "--rtc-us") sim::rtc_base_us = strtod(v, nullptr);
    else if (a == "--loop-us") host::loop_period_us = strtod(v, nullptr);
    else if (a == "--shc-rx-capacity") Serial1.rx_capacity = (size_t)strtoul(v, nullptr, 10);
    else if (a == "--gnss") host::set_gnss(v, v);
    else if (a == "--step-history")
    {
      char* end = nullptr;
      unsigned long long n = strtoull(v, &end, 10);
      if (!*v || *end || n == 0 || n > (1ull << 28)) host::die("bad --step-history", v);
      for (sim::Motor& m : sim::motors) m.capacity = (size_t)n;
    }
    else host::die("unknown argument", argv[i - 1]);
  }
  if (host::eeprom_path.empty()) host::die("--eeprom is required", nullptr);
  if (!(host::loop_period_us > 0)) host::die("--loop-us must be positive", nullptr);
  host::eeprom_load();

  /* The motors' step and direction lines, as the board wires them (Pins.TeenAstro.h). */
  sim::motors[0].wire(Axis1StepPin, Axis1DirPin, Axis1Reverse != 0);
  sim::motors[1].wire(Axis2StepPin, Axis2DirPin, Axis2Reverse != 0);

  application.setup();
  host::loop_next_us = sim::now_us;
  host::flush_tx();
  host::eeprom_save();
  fprintf(host::proto, "boot %lld\n", host::ns_of(sim::now_us));
  fflush(host::proto);
  host::serve();
}
