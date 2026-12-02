// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/program.h, what the shims reach of the program
// AUTHOR: engineer
// DATE: 2026-10-16 (the line, either one; the restart's motive: 2026-10-16, #109)
// STATUS: active
#pragma once

class Line;

namespace program
{

/// The hand controller's line, the relay's or the UART (Serial.end() closes it).
Line *link();

/// Restarts the program, as the board's reset reruns setup(): logged with `why` (what asked for it),
/// then the program executes
/// itself again with the same arguments (execv of /proc/self/exe). What survives is what survives
/// a reset of the board: the committed EEPROM (its file), nothing else; the restarted program pushes
/// neither time nor site to the mount, as the first one did not. If the exec fails, the program
/// exits with status 75 (EX_TEMPFAIL), for its supervisor to start it again.
[[noreturn]] void restart(const char *why);

/// How many times this program restarted itself (CYCLOPS_SHC_RESTARTS, passed across the exec).
int restarts();

} // namespace program
