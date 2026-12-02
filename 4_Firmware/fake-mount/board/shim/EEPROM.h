/*
 * SOURCE: cyclops — 4_Firmware/fake-mount/board/shim/EEPROM.h, the board's EEPROM
 * AUTHOR: engineer
 * DATE: 2026-10-15
 * STATUS: active
 *
 * Replaces TeenAstroEmulator/shim/EEPROM.h of TeenAstro (GPLv3, commit efe66bd). The upstream class
 * holds its bytes in each object, while the firmware writes through two objects of that class:
 * `EEPROM`, and `XEEPROM`, which derives from it (XEEPROM.hpp). On the Teensy, both reach the same
 * memory. Here too: every object reads and writes `sim::eeprom` below.
 *
 * The size is the Teensy 3.2's, 2048 bytes. Out of range, a read gives 0 and a write does
 * nothing, as Teensy's eeprom_read_byte/eeprom_write_byte do. An erased EEPROM reads 0xFF.
 * board.cpp loads the bytes from a file at power-on and writes them back after every request
 * that changed them: a byte written is kept, as on the chip, whatever ends the board's life.
 */
#pragma once
#include <cstdint>
#include <cstring>

namespace sim {
static constexpr int kEepromSize = 2048;
static uint8_t eeprom[kEepromSize];
static bool eeprom_dirty = false;
}  // namespace sim

class EEPROMClass {
public:
  uint8_t read(int addr) const
  {
    if (addr < 0 || addr >= sim::kEepromSize) return 0;
    return sim::eeprom[addr];
  }

  void write(int addr, uint8_t val)
  {
    if (addr < 0 || addr >= sim::kEepromSize) return;
    if (sim::eeprom[addr] != val)
    {
      sim::eeprom[addr] = val;
      sim::eeprom_dirty = true;
    }
  }

  void update(int addr, uint8_t val) { write(addr, val); }
  void begin(int) {}
  void commit() {}
  uint16_t length() const { return sim::kEepromSize; }

  template <typename T>
  T& get(int addr, T& val) const
  {
    uint8_t* p = (uint8_t*)&val;
    for (int i = 0; i < (int)sizeof(T); i++) p[i] = read(addr + i);
    return val;
  }

  template <typename T>
  const T& put(int addr, const T& val)
  {
    const uint8_t* p = (const uint8_t*)&val;
    for (int i = 0; i < (int)sizeof(T); i++) write(addr + i, p[i]);
    return val;
  }
};

static EEPROMClass EEPROM;
