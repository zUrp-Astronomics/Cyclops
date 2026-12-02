// See numbers.h.

#include "numbers.h"

#include <cerrno>
#include <cstdlib>

namespace numbers
{

bool parse(const char *text, long lo, long hi, long &out)
{
    if (text == nullptr)
        return false;
    // strtol skips leading spaces itself: refused here, as anything after the digits.
    const char first = text[0];
    if (!(first == '+' || first == '-' || (first >= '0' && first <= '9')))
        return false;
    char *end = nullptr;
    errno = 0;
    const long value = std::strtol(text, &end, 10);
    if (errno != 0 || end == text || *end != '\0' || value < lo || value > hi)
        return false;
    // A sign alone: strtol reads no digit, end == text, refused above.
    out = value;
    return true;
}

} // namespace numbers
