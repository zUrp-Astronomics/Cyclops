// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/line.h, the hand controller's line to the main unit
// AUTHOR: engineer
// DATE: 2026-10-16 (#109)
// STATUS: active
//
// The transport LX200Client speaks on (IX200Transport, the one it takes built with
// TEENASTRO_NATIVE_BUILD), which the program can also close: Serial.end(), which the mount-type
// menu calls before its reset (Settings_Mount.cpp:138). Two lines, chosen on the command line:
//   - the liaison's LX200 relay, over TCP (src/relay_link.h, --relay): the product's way, the
//     liaison alone holding the wire to the board;
//   - the Pi's UART, straight to the board's hand-controller port (src/serial_link.h, --serial): as
//     the hand controller speaks on its own board, for the trial of the minimal image (#109).
#pragma once

#include <IX200Transport.h>

class Line : public IX200Transport
{
    public:
        /// Closes the line; the next write opens it again.
        virtual void close() = 0;
};
