// The numbers the program reads from its command line and its environment, read whole and in range:
// `4031x`, `12 `, an empty string, a sign alone, or a value past the range are refused, never taken
// for a neighbour (std::atoi takes `4031x` for 4031, and a value past `int` is undefined behaviour).
#pragma once

namespace numbers
{

/// `text`, a decimal integer from `lo` to `hi`, with an optional sign and nothing else before or
/// after its digits: true, and `out` set. Anything else: false, `out` unchanged.
bool parse(const char *text, long lo, long hi, long &out);

} // namespace numbers
