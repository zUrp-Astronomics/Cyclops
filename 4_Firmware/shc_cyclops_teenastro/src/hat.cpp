// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/hat.cpp, the HAT's lines and the backend in use
// AUTHOR: engineer
// DATE: 2026-10-16
// STATUS: active

#include "hat.h"
#include "journal.h"

#include <cstdio>
#include <cstdlib>

namespace hat
{

std::vector<Line> lines()
{
    std::vector<Line> out = {{pin::DC, true, false}, {pin::RST, true, false}};
    for (int k = 0; k < 7; ++k)
        if (SHC_PINS[k] != NONE)
            out.push_back({SHC_PINS[k], false, SHC_ACTIVE[k]});
    return out;
}

namespace
{
std::unique_ptr<Backend> g_backend;
}

Backend &backend()
{
    if (!g_backend)
    {
        journal::err("shc: no HAT backend chosen before use");
        journal::flush(journal::EXIT_FLUSH_MS);
        std::abort();
    }
    return *g_backend;
}

void use(std::unique_ptr<Backend> backend)
{
    g_backend = std::move(backend);
}

} // namespace hat
