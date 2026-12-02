# SOURCE: cyclops — 4_Firmware/shc_cyclops_teenastro/Makefile, builds and tests the TeenAstro hand controller on Linux
# AUTHOR: engineer
# DATE: 2026-10-16 (the UART line, `make serial` with upstream's delays, its tests: 2026-10-16, #109;
# liaison_tests, the hand controller through the liaison: 2026-10-17, #147; one target per suite: 2026-10-18, #159)
# STATUS: active
#
# Builds, into build/:
#   shc_cyclops_teenastro   TeenAstro's hand controller (upstream/TeenAstroSHC at efe66bd, its
#                           libraries and U8g2), over the shims of shim/, with the entry and the HAT
#                           backends of src/; the HAT is chosen at run time (--hat linux|sim), the
#                           line too (--relay, the liaison's; --serial, the board's port itself)
#   hat_tests               the HAT's pin table against the ticket's, and the linux backend on
#                           devices that refuse its requests (no rig)
#   unit_tests              dtostrf, the EEPROM's commit, the numbers read and the options refused
#                           (no rig: the program alone, SHC)
#   journal_tests           the journal (src/journal.*) alone, on a pipe held then dead (no rig)
#   serial_tests            the hand controller of `make serial` against the fake mount, straight on
#                           its port, through a pseudo-terminal
#   liaison_tests           the hand controller against the fake mount through the liaison
#                           (cyclops-liaison, LIAISON, built by cargo), on its relay; the effect read
#                           on the bridge's USB port
# (serial_tests and liaison_tests stand on tests/harness.* and tests/shc_rig.*).
# and, by `make serial`, into build/serial/:
#   shc_cyclops_teenastro   the same program built with upstream's delays, for the board's port
#                           itself (--serial): the minimal image's (#109, image/README.md)
#
# `make` and `make serial` build the program and need only a C/C++ compiler and the Linux headers
# (CC, CXX, CFLAGS, CXXFLAGS: the cross compiler's, for the Pi); `make check`
# also builds the tests and runs them: they need the fake mount's bridge (BRIDGE) and the liaison
# (LIAISON), both built by cargo, and nothing else.
#
# The TeenAstro files are compiled as upstream's emulator compiles them (TeenAstroEmulator/
# platformio.ini: -fpermissive, -funsigned-char, the Wemos D1 mini's defines), Cyclops's own with
# -Wall -Wextra -Werror.

CXX ?= c++
CC ?= cc
CXXFLAGS ?= -O2 -g
CFLAGS ?= -O2 -g
BRIDGE ?= ../target/debug/cyclops-fake-mount-bridge
LIAISON ?= ../target/debug/cyclops-liaison

# The hand controller's delays (ms), above the longest wait a frame meets behind the liaison's
# traffic, its session opening, measured at the board's speed (README, « Delays »; judged under
# them in virtual time by the liaison's test the_wait_of_the_handsets_frames_behind_the_liaison_is_measured,
# logged at the board's speed by relay_wait_at_board_speed of liaison_tests):
#   SHC_TIMEOUT_MS      the LX200Client instance's delay (its constructor; upstream: 30 ms);
#   LX200_GXAS_TIMEOUT  :GXAS#'s, the permanent polling (patches/0002; upstream: 80 ms).
SHC_TIMEOUT_MS ?= 4000
LX200_GXAS_TIMEOUT ?= 4000
# Upstream's own, those of the board's hand controller alone on its line (LX200Client.h:28-30:
# LX200_DEFAULT_TIMEOUT, LX200_GXAS_TIMEOUT; TeenAstroSHC.ino:36 builds its client with the
# default): `make serial`'s, for the board's port itself.
UPSTREAM_TIMEOUT_MS := 30
UPSTREAM_GXAS_TIMEOUT := 80

BUILD := build
UP := upstream
L := $(UP)/libraries

UPSTREAM_INCLUDES := -I$(UP)/TeenAstroSHC -I$(L)/U8g2/src -I$(L)/U8g2/src/clib -I$(L)/U8g2ext/src \
	-I$(L)/TeenAstroPad/src -I$(L)/OneButton/src -I$(L)/TeenAstroLX200io/src -I$(L)/TeenAstroCommandDef/src \
	-I$(L)/TeenAstroMath/src -I$(L)/TeenAstroMountStatus -I$(L)/TeenAstroCatalog/src -I$(L)/TeenAstroWifi/src \
	-I$(L)/TeenAstoCustomizations -I$(L)/ephemeris-master -I$(L)/TeenAstroLanguage/src
# The board: a Wemos D1 mini (ESP8266), as upstream's emulator defines it (it selects ESP.reset(),
# SmartController.cpp:380, and `Ser` = Serial, SmartController.h:9). TEENASTRO_NATIVE_BUILD:
# LX200Client on an IX200Transport (src/relay_link.h). No HW I2C nor SPI from U8x8lib.cpp: the
# HAT's callbacks are shim/u8x8_hat.cpp. LANGUAGE is not defined: French, the default
# (TeenAstroLanguage.h).
DEFINES := -DARDUINO=10800 -DARDUINO_ESP8266_WEMOS_D1MINI -DARDUINO_ARCH_ESP8266 -DTEENASTRO_NATIVE_BUILD \
	-DU8X8_NO_HW_I2C -DU8X8_NO_HW_SPI -DSHC_TIMEOUT_MS=$(SHC_TIMEOUT_MS) -DLX200_GXAS_TIMEOUT=$(LX200_GXAS_TIMEOUT)
# -MMD -MP: each object's header dependencies, in build/**/*.d.
COMMON := -MMD -MP -funsigned-char -Ishim $(UPSTREAM_INCLUDES) $(DEFINES)
CXXCOMMON := -std=gnu++17 $(COMMON)

SHC_SOURCES := $(wildcard $(UP)/TeenAstroSHC/*.cpp)
LIB_SOURCES := $(L)/TeenAstroPad/src/TeenAstroPad.cpp $(L)/OneButton/src/OneButton.cpp $(wildcard $(L)/U8g2ext/src/*.cpp) \
	$(L)/TeenAstroLX200io/src/LX200Client.cpp $(L)/TeenAstroLX200io/src/LX200Navigation.cpp \
	$(L)/TeenAstroCommandDef/src/CommandCodec.cpp $(L)/TeenAstroMountStatus/TeenAstroMountStatus.cpp \
	$(L)/TeenAstroCatalog/src/TeenAstroCatalog.cpp $(L)/TeenAstroMath/src/TeenAstroMath.cpp \
	$(L)/ephemeris-master/Calendar.cpp $(L)/ephemeris-master/Ephemeris.cpp
# U8g2's C core, all of it but the fonts: fonts/u8g2_fonts_shc.c holds the ones the hand controller uses.
U8G2_SOURCES := $(filter-out %/u8g2_fonts.c %/u8x8_fonts.c,$(wildcard $(L)/U8g2/src/clib/*.c)) fonts/u8g2_fonts_shc.c
SHIM_SOURCES := shim/arduino.cpp shim/eeprom.cpp shim/TeenAstroWifi_stub.cpp shim/u8x8_hat.cpp
OWN_SOURCES := src/main.cpp src/journal.cpp src/hat.cpp src/hat_linux.cpp src/hat_sim.cpp src/relay_link.cpp src/serial_link.cpp \
	src/screen_text.cpp src/numbers.cpp

UPSTREAM_OBJECTS := $(patsubst %.cpp,$(BUILD)/%.o,$(SHC_SOURCES) $(LIB_SOURCES))
U8G2_OBJECTS := $(patsubst %.c,$(BUILD)/%.o,$(U8G2_SOURCES))
OWN_OBJECTS := $(patsubst %.cpp,$(BUILD)/%.o,$(SHIM_SOURCES) $(OWN_SOURCES))

# The screen's text, caught on its way into U8g2 (src/screen_text.cpp).
WRAPPED := u8g2_DrawStr u8g2_DrawStrX2 u8g2_DrawUTF8 u8g2_DrawUTF8X2 u8g2_DrawGlyph u8g2_DrawGlyphX2 \
	u8g2_ClearBuffer u8g2_FirstPage u8g2_NextPage u8g2_SendBuffer
WRAP_FLAGS := $(foreach f,$(WRAPPED),-Wl,--wrap=$(f))

.PHONY: all serial tests check clean
all: $(BUILD)/shc_cyclops_teenastro $(BUILD)/hat_tests $(BUILD)/journal_tests $(BUILD)/unit_tests

# The program with upstream's delays, in its own directory (the delays are compiled in): a make of
# this Makefile with BUILD and the delays given, so the same rules, the same flags, CC and CXX.
SERIAL_BUILD := $(BUILD)/serial
serial:
	$(MAKE) BUILD=$(SERIAL_BUILD) SHC_TIMEOUT_MS=$(UPSTREAM_TIMEOUT_MS) LX200_GXAS_TIMEOUT=$(UPSTREAM_GXAS_TIMEOUT) \
		$(SERIAL_BUILD)/shc_cyclops_teenastro

# The delays are compiled in: a change of them rebuilds what uses them.
$(BUILD)/delays.stamp: FORCE
	@mkdir -p $(BUILD)
	@echo "$(SHC_TIMEOUT_MS) $(LX200_GXAS_TIMEOUT)" | cmp -s - $@ || echo "$(SHC_TIMEOUT_MS) $(LX200_GXAS_TIMEOUT)" >$@
FORCE:

# SmartController.cpp gets the HAT's screen class (patches/0001).
$(BUILD)/$(UP)/TeenAstroSHC/SmartController.o: EXTRA := -include shim/u8g2_ext_hat.h

$(BUILD)/$(UP)/%.o: $(UP)/%.cpp $(BUILD)/delays.stamp
	@mkdir -p $(dir $@)
	$(CXX) $(CXXFLAGS) $(CXXCOMMON) -fpermissive -w $(EXTRA) -c $< -o $@

$(BUILD)/$(UP)/%.o: $(UP)/%.c
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS) $(COMMON) -w -c $< -o $@

$(BUILD)/fonts/%.o: fonts/%.c
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS) $(COMMON) -w -c $< -o $@

$(BUILD)/shim/%.o: shim/%.cpp shim/*.h src/*.h $(BUILD)/delays.stamp
	@mkdir -p $(dir $@)
	$(CXX) $(CXXFLAGS) $(CXXCOMMON) -Wall -Wextra -Werror -c $< -o $@

$(BUILD)/src/%.o: src/%.cpp src/*.h shim/*.h $(BUILD)/delays.stamp
	@mkdir -p $(dir $@)
	$(CXX) $(CXXFLAGS) $(CXXCOMMON) -Wall -Wextra -Werror -c $< -o $@

$(BUILD)/shc_cyclops_teenastro: $(OWN_OBJECTS) $(UPSTREAM_OBJECTS) $(U8G2_OBJECTS)
	$(CXX) $(CXXFLAGS) -o $@ $^ $(WRAP_FLAGS) -lpthread

# --- Tests ------------------------------------------------------------------------------------

# The tests read the reply forms from the upstream table (CommandMeta.h, header only), in this
# copy of TeenAstro's libraries.
TEST_INCLUDES := -Isrc -Itests -I$(L)/TeenAstroCommandDef/src

$(BUILD)/hat_tests: tests/hat_tests.cpp $(BUILD)/src/hat.o $(BUILD)/src/hat_linux.o $(BUILD)/src/journal.o src/hat.h
	@mkdir -p $(dir $@)
	$(CXX) $(CXXFLAGS) -std=c++17 -Isrc -Wall -Wextra -Werror -o $@ tests/hat_tests.cpp $(BUILD)/src/hat.o \
		$(BUILD)/src/hat_linux.o $(BUILD)/src/journal.o -lpthread

# The shims' dtostrf (header only) and EEPROM, the numbers' parser; the program itself run by SHC.
$(BUILD)/unit_tests: tests/unit_tests.cpp $(BUILD)/shim/eeprom.o $(BUILD)/src/numbers.o $(BUILD)/src/journal.o \
		shim/dtostrf.h shim/EEPROM.h src/numbers.h
	@mkdir -p $(dir $@)
	$(CXX) $(CXXFLAGS) -std=c++17 -Ishim -Isrc -Wall -Wextra -Werror -o $@ tests/unit_tests.cpp \
		$(BUILD)/shim/eeprom.o $(BUILD)/src/numbers.o $(BUILD)/src/journal.o -lpthread

$(BUILD)/journal_tests: tests/journal_tests.cpp $(BUILD)/src/journal.o src/journal.h
	@mkdir -p $(dir $@)
	$(CXX) $(CXXFLAGS) -std=c++17 -Isrc -Wall -Wextra -Werror -o $@ tests/journal_tests.cpp \
		$(BUILD)/src/journal.o -lpthread

$(BUILD)/tests/%.o: tests/%.cpp tests/*.h
	@mkdir -p $(dir $@)
	$(CXX) $(CXXFLAGS) -std=c++17 -DTEENASTRO_NATIVE_BUILD -funsigned-char $(TEST_INCLUDES) \
		-Wall -Wextra -Werror -c $< -o $@

$(BUILD)/serial_tests: $(BUILD)/tests/serial_tests.o $(BUILD)/tests/shc_rig.o $(BUILD)/tests/harness.o
	$(CXX) $(CXXFLAGS) -o $@ $^ -lpthread

$(BUILD)/liaison_tests: $(BUILD)/tests/liaison_tests.o $(BUILD)/tests/shc_rig.o $(BUILD)/tests/harness.o
	$(CXX) $(CXXFLAGS) -o $@ $^ -lpthread

tests: $(BUILD)/serial_tests $(BUILD)/liaison_tests $(BUILD)/hat_tests $(BUILD)/journal_tests $(BUILD)/unit_tests

# SERIAL_TESTS: names of serial_tests' tests to run (all by default; "none": none of them);
# LIAISON_TESTS: liaison_tests'.
# RUN_HAT: the program's own units, no rig: the pin table and the linux backend, the journal (#383),
# then the shims, the numbers and the options (#392).
RUN_HAT = $(BUILD)/hat_tests && $(BUILD)/journal_tests && SHC=$(abspath $(BUILD)/shc_cyclops_teenastro) $(BUILD)/unit_tests
RUN_SERIAL = SHC=$(abspath $(SERIAL_BUILD)/shc_cyclops_teenastro) BRIDGE=$(abspath $(BRIDGE)) \
	$(BUILD)/serial_tests $(SERIAL_TESTS)
RUN_LIAISON = SHC=$(abspath $(BUILD)/shc_cyclops_teenastro) BRIDGE=$(abspath $(BRIDGE)) LIAISON=$(abspath $(LIAISON)) \
	$(BUILD)/liaison_tests $(LIAISON_TESTS)

# `check`: the three suites, one after the other, stopped at the first that fails. `check-hat`,
# `check-serial`, `check-liaison`: one suite each, as ci/shc.sh runs them (#159).
.PHONY: check-hat check-serial check-liaison
check: all serial tests
	$(RUN_HAT)
	$(RUN_SERIAL)
	$(RUN_LIAISON)
check-hat: all
	$(RUN_HAT)
check-serial: serial tests
	$(RUN_SERIAL)
check-liaison: all tests
	$(RUN_LIAISON)

clean:
	rm -rf $(BUILD)

-include $(shell find $(BUILD) -name '*.d' 2>/dev/null)
