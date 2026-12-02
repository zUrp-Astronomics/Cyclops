// SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/shim/WiFiClient.h, the ESP8266 networking types TeenAstroWifi.h names
// AUTHOR: engineer
// DATE: 2026-10-16
// STATUS: active
//
// Cyclops's code. The hand controller's wifi (TeenAstroWifi, on the ESP8266) is out of Cyclops's
// scope: its class is compiled from upstream's header, TeenAstroWifi.h (for its EEPROM map, which the
// hand controller uses: EEPROM_DISPLAY180, EEPROM_Contrast…), and implemented by a stub
// (TeenAstroWifi_stub.cpp). The header declares static members of these types; they are never
// defined nor used, and need no more than a name. ESP8266WiFi.h, ESP8266WebServer.h,
// ESP8266WiFiAP.h and ESP8266HTTPUpdateServer.h include this file.
#pragma once

#include <Arduino.h>

class IPAddress
{
public:
  uint8_t octets[4] {0, 0, 0, 0};
};
class WiFiClient
{
};
class WiFiServer
{
public:
  explicit WiFiServer(int) {}
};
class String;
class ESP8266WebServer
{
public:
  explicit ESP8266WebServer(int) {}
};
