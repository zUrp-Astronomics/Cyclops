// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/src/screen_text.cpp, what the hand controller writes on its screen, as text
// AUTHOR: engineer
// DATE: 2026-10-16
// STATUS: active
//
// The simulated HAT shows its screen as pixels (the SH1106's RAM) and, to be read by a test, as the
// strings drawn into the last complete frame. Those strings are caught on their way into U8g2, at
// link time: the Makefile links with `-Wl,--wrap=<f>` for the U8g2 functions below, so every call
// made from another object file (the hand controller, U8g2ext, U8g2's own message, button and
// selection-list files) reaches __wrap_<f>, which calls the real __real_<f> and, if the backend
// records text, records the string with its position and draw colour. Nothing of U8g2 or of the hand
// controller changes; the hardware backend records nothing.
//
// A frame starts at u8g2_ClearBuffer or u8g2_FirstPage and ends at u8g2_SendBuffer or at the
// u8g2_NextPage that returns 0. u8g2_DrawStr draws bytes as Latin-1 glyphs (the _te fonts): they are
// written in UTF-8 here; u8g2_DrawUTF8 is UTF-8 already; a glyph is its code point.

#include "hat.h"

#include <u8g2.h>

#include <string>

extern "C" {
u8g2_uint_t __real_u8g2_DrawStr(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str);
u8g2_uint_t __real_u8g2_DrawStrX2(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str);
u8g2_uint_t __real_u8g2_DrawUTF8(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str);
u8g2_uint_t __real_u8g2_DrawUTF8X2(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str);
u8g2_uint_t __real_u8g2_DrawGlyph(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, uint16_t encoding);
u8g2_uint_t __real_u8g2_DrawGlyphX2(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, uint16_t encoding);
void __real_u8g2_ClearBuffer(u8g2_t *u8g2);
void __real_u8g2_FirstPage(u8g2_t *u8g2);
uint8_t __real_u8g2_NextPage(u8g2_t *u8g2);
void __real_u8g2_SendBuffer(u8g2_t *u8g2);

u8g2_uint_t __wrap_u8g2_DrawStr(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str);
u8g2_uint_t __wrap_u8g2_DrawStrX2(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str);
u8g2_uint_t __wrap_u8g2_DrawUTF8(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str);
u8g2_uint_t __wrap_u8g2_DrawUTF8X2(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str);
u8g2_uint_t __wrap_u8g2_DrawGlyph(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, uint16_t encoding);
u8g2_uint_t __wrap_u8g2_DrawGlyphX2(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, uint16_t encoding);
void __wrap_u8g2_ClearBuffer(u8g2_t *u8g2);
void __wrap_u8g2_FirstPage(u8g2_t *u8g2);
uint8_t __wrap_u8g2_NextPage(u8g2_t *u8g2);
void __wrap_u8g2_SendBuffer(u8g2_t *u8g2);
}

namespace
{

void appendUtf8(std::string &out, unsigned code)
{
    if (code < 0x80)
        out += static_cast<char>(code);
    else if (code < 0x800)
    {
        out += static_cast<char>(0xc0 | (code >> 6));
        out += static_cast<char>(0x80 | (code & 0x3f));
    }
    else
    {
        out += static_cast<char>(0xe0 | (code >> 12));
        out += static_cast<char>(0x80 | ((code >> 6) & 0x3f));
        out += static_cast<char>(0x80 | (code & 0x3f));
    }
}

std::string latin1(const char *s)
{
    std::string out;
    for (; s != nullptr && *s != '\0'; ++s)
        appendUtf8(out, static_cast<unsigned char>(*s));
    return out;
}

bool validUtf8(const char *s)
{
    for (const unsigned char *p = reinterpret_cast<const unsigned char *>(s); *p != 0;)
    {
        int more = *p < 0x80 ? 0 : (*p & 0xe0) == 0xc0 ? 1 : (*p & 0xf0) == 0xe0 ? 2 : (*p & 0xf8) == 0xf0 ? 3 : -1;
        if (more < 0)
            return false;
        ++p;
        for (; more > 0; --more, ++p)
            if ((*p & 0xc0) != 0x80)
                return false;
    }
    return true;
}

/// A string given to u8g2_DrawUTF8: UTF-8 as it is; some of the hand controller's carry Latin-1
/// bytes (a degree sign, 0xb0): they are written here as Latin-1.
std::string utf8(const char *s)
{
    if (s == nullptr)
        return std::string();
    return validUtf8(s) ? std::string(s) : latin1(s);
}

void record(u8g2_t *u8g2, int x, int y, const std::string &text)
{
    hat::Backend &b = hat::backend();
    if (b.recordsText() && !text.empty())
        b.text(x, y, u8g2->draw_color, text);
}

void frameDone(u8g2_t *u8g2)
{
    hat::backend().frameDone(u8g2->cb == &u8g2_cb_r2 ? 2 : 0);
}

} // namespace

extern "C" {

u8g2_uint_t __wrap_u8g2_DrawStr(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str)
{
    record(u8g2, x, y, latin1(str));
    return __real_u8g2_DrawStr(u8g2, x, y, str);
}

u8g2_uint_t __wrap_u8g2_DrawStrX2(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str)
{
    record(u8g2, x, y, latin1(str));
    return __real_u8g2_DrawStrX2(u8g2, x, y, str);
}

u8g2_uint_t __wrap_u8g2_DrawUTF8(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str)
{
    record(u8g2, x, y, utf8(str));
    return __real_u8g2_DrawUTF8(u8g2, x, y, str);
}

u8g2_uint_t __wrap_u8g2_DrawUTF8X2(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, const char *str)
{
    record(u8g2, x, y, utf8(str));
    return __real_u8g2_DrawUTF8X2(u8g2, x, y, str);
}

u8g2_uint_t __wrap_u8g2_DrawGlyph(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, uint16_t encoding)
{
    std::string g;
    appendUtf8(g, encoding);
    record(u8g2, x, y, g);
    return __real_u8g2_DrawGlyph(u8g2, x, y, encoding);
}

u8g2_uint_t __wrap_u8g2_DrawGlyphX2(u8g2_t *u8g2, u8g2_uint_t x, u8g2_uint_t y, uint16_t encoding)
{
    std::string g;
    appendUtf8(g, encoding);
    record(u8g2, x, y, g);
    return __real_u8g2_DrawGlyphX2(u8g2, x, y, encoding);
}

void __wrap_u8g2_ClearBuffer(u8g2_t *u8g2)
{
    hat::backend().frameStart();
    __real_u8g2_ClearBuffer(u8g2);
}

void __wrap_u8g2_FirstPage(u8g2_t *u8g2)
{
    hat::backend().frameStart();
    __real_u8g2_FirstPage(u8g2);
}

uint8_t __wrap_u8g2_NextPage(u8g2_t *u8g2)
{
    const uint8_t more = __real_u8g2_NextPage(u8g2);
    if (more == 0)
        frameDone(u8g2);
    return more;
}

void __wrap_u8g2_SendBuffer(u8g2_t *u8g2)
{
    __real_u8g2_SendBuffer(u8g2);
    frameDone(u8g2);
}

} // extern "C"
