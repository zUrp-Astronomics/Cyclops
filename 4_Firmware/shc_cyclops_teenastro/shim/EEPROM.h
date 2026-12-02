// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/shim/EEPROM.h, the ESP8266's emulated EEPROM, in a file
// AUTHOR: engineer
// DATE: 2026-10-16 (a missing file's contrast: 2026-10-17, #117)
// STATUS: active
//
// Cyclops's code. On the Wemos D1 mini the EEPROM is a flash sector: EEPROM.begin(n) copies n bytes
// of it into RAM (SmartController.cpp:23-27 asks 1024 when length() is still 0), read()/write()/
// get()/put() work on the copy, commit() writes the copy back. A reset loses what was not committed.
// Here the sector is a file, at the path the program is given (--eeprom): begin() reads it, commit()
// replaces it atomically and durably (a temporary file synced, renamed over it, the directory synced:
// shim/eeprom.cpp), says any step that fails and returns false then, and a restart (ESP.reset(), a
// re-exec) loses what was not committed, as on the board.
//
// A missing file (a new card: before setup() has ever committed) starts as zeros everywhere but the
// screen's contrast, EEPROM_Contrast (TeenAstroWifi.h:90), which starts at FRESH_CONTRAST (#117):
// with a 0 there the hand controller drives the SH1106 at contrast 0 (SmartController.cpp:79-80)
// and the HAT's screen shows nothing readable. 255 is the contrast menu's « Max » (Settings_SHC.cpp:
// 172) and its fallback (:175). What setup() writes next, T1 and T2 raised to 3 and committed
// (SmartController.cpp:81-94), is its own doing; the contrast byte is committed with them. Zeros
// elsewhere are the state the hand controller's own factory reset leaves (resetSHC,
// Settings_SHC.cpp:208-222, writes 0 everywhere, the contrast included: a factory reset made on the
// HAT gives contrast 0 again, as upstream wrote it). The board's own state when new is not known here
// (the ESP8266 core is not copied): an erased flash would give 0xFF, which the hand controller reads
// as « display rotated » and « visitor mode » (SmartController.cpp:68-69) as well as contrast 255;
// this file gives neither of the first two.
#pragma once

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <string>

class EEPROMClass
{
public:
  static constexpr size_t CAPACITY = 4096;
  /// EEPROM_Contrast (TeenAstroWifi.h:90; shim/TeenAstroWifi_stub.cpp holds the two equal), and
  /// what it holds when the file is missing (above).
  static constexpr int CONTRAST_ADDRESS = 20;
  static constexpr uint8_t FRESH_CONTRAST = 255;

  /// The file that holds the EEPROM; set by the program before setup().
  void setPath(const std::string &path) { m_path = path; }
  const std::string &path() const { return m_path; }

  void begin(size_t size);
  size_t length() const { return m_size; }
  uint8_t read(int address) const
  {
    return (address >= 0 && (size_t)address < m_size) ? m_data[address] : 0;
  }
  void write(int address, uint8_t value)
  {
    if (address >= 0 && (size_t)address < m_size)
      m_data[address] = value;
  }
  void update(int address, uint8_t value) { write(address, value); }
  bool commit();
  template <typename T> T &get(int address, T &value)
  {
    if (address >= 0 && (size_t)address + sizeof(T) <= m_size)
      std::memcpy(&value, m_data + address, sizeof(T));
    return value;
  }
  template <typename T> const T &put(int address, const T &value)
  {
    if (address >= 0 && (size_t)address + sizeof(T) <= m_size)
      std::memcpy(m_data + address, &value, sizeof(T));
    return value;
  }
  uint8_t &operator[](int address) { return m_data[address]; }

private:
  std::string m_path {"shc-eeprom.bin"};
  uint8_t m_data[CAPACITY] {};
  size_t m_size {0};
};

extern EEPROMClass EEPROM;
