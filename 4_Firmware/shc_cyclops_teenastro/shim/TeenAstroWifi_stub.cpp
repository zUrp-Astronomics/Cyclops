// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/shim/TeenAstroWifi_stub.cpp, the hand controller's wifi, off
// AUTHOR: engineer
// DATE: 2026-10-16 (the EEPROM map's contrast held against the EEPROM shim's: 2026-10-17, #117)
// STATUS: active
//
// Cyclops's code, written after upstream's own stub for its emulator
// (TeenAstroEmulator/shim/TeenAstroWifi_stub.cpp), which is not copied: it defines static members
// of ESP8266 types this port does not have. The real TeenAstroPad is kept (ticket #100); it owns a
// TeenAstroWifi (TeenAstroPad.h:17) and calls the functions below. The wifi of the ESP8266 is out of
// Cyclops's scope: it is off and stays off. The wifi menu (Settings_Wifi.cpp) still shows; turning
// the wifi on does nothing (turnWifiOn), and the hand controller, built without EMU_SHC, sends no
// :EW…# (Settings_Wifi.cpp:21-24).

#include <EEPROM.h>
#include <TeenAstroWifi.h>

// The EEPROM shim gives a missing file a visible contrast at this address (shim/EEPROM.h, #117): it
// is the hand controller's, from its EEPROM map.
static_assert(EEPROMClass::CONTRAST_ADDRESS == EEPROM_Contrast, "the EEPROM shim's contrast is not EEPROM_Contrast");

LX200Client *TeenAstroWifi::s_client = nullptr;
char TeenAstroWifi::masterPassword[40] = "";

bool TeenAstroWifi::isWifiOn()
{
  return false;
}

bool TeenAstroWifi::isWifiRunning()
{
  return false;
}

void TeenAstroWifi::turnWifiOn(bool)
{
}

void TeenAstroWifi::setup()
{
}

void TeenAstroWifi::update()
{
}

void TeenAstroWifi::getIP(uint8_t *ip)
{
  std::memset(ip, 0, 4);
}

int TeenAstroWifi::getWifiMode()
{
  return 4; // WifiMode::OFF (TeenAstroWifi.h)
}

const char *TeenAstroWifi::getPassword()
{
  return masterPassword;
}

bool TeenAstroWifi::setWifiMode(int)
{
  return false;
}

void TeenAstroWifi::getStationName(int, char *ssid)
{
  ssid[0] = '\0';
}
