################################################################################
#
# shc-cyclops-teenastro
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/shc-cyclops-teenastro/shc-cyclops-teenastro.mk
# AUTHOR: engineer
# DATE: 2026-10-16 (#109)
# STATUS: active
#
# TeenAstro's hand controller on Linux (4_Firmware/shc_cyclops_teenastro/, #100): built by its own
# Makefile, unchanged, with the image's toolchain, for the line the image gives it — the delays are
# compiled in, one program per line (Config.in's choice):
# - BR2_PACKAGE_SHC_CYCLOPS_TEENASTRO_SERIAL, the default, the hand controller's image (#109): its
#   `serial` target, the program with upstream's delays (30 ms, 80 ms for :GXAS#), those of the
#   board's hand controller alone on its line, for the mount's hand-controller port on the Pi's
#   UART (--serial); what starts it is that image's (board/zero2w-shc/overlay: /etc/init.d/S35shc,
#   /usr/lib/cyclops-shc/shc-run);
# - BR2_PACKAGE_SHC_CYCLOPS_TEENASTRO_RELAY, the product image (#334): its default program,
#   build/shc_cyclops_teenastro, with the relay's delays (4 000 ms for both: the hand controller's
#   README, « The line: the relays, and the delays »), for the liaison's relay (--relay); the
#   supervisor starts it (board/zero2w-ost/overlay/etc/cyclops/supervisor.json);
#   with BR2_PACKAGE_SHC_CYCLOPS_TEENASTRO_SERIAL_FALLBACK, the product image's too, the `serial`
#   target as well, installed beside it as /usr/bin/shc_cyclops_teenastro-serial: the hand
#   controller alone on the UART, with upstream's delays, once the supervisor's fallback has
#   replaced the liaison (7_Docs/contrat-superviseur.md § 7).
# Installed as /usr/bin/shc_cyclops_teenastro either way; `--print-config` says which delays.
#
# The Makefile's variables, given on make's command line, so that its `serial` target hands them
# to the make it runs: CXX and CXXFLAGS for TeenAstro's C++ and Cyclops's, CC and CFLAGS for U8g2's
# C (its core and the fonts) — the image's, all four. The program needs no library beyond the C and
# C++ ones (the HAT through the kernel's spidev and GPIO character device; the GPIO v2 interface
# is defined by src/gpio_v2.h when the toolchain's kernel headers predate it, as the Bootlin
# toolchain's, Linux 5.4's).
#
# The source is the hand controller's directory of this repository (SITE_METHOD local: Buildroot
# copies it into its build directory, downloads nothing). A `build/` left there by a build on the
# host is removed from the copy before make, so that no host object is linked. Local packages have
# no version: Buildroot does not see a change of the source, and ci/image-shc.sh removes the build
# directory before every build; by hand, `make shc-cyclops-teenastro-rebuild all`. Only the program
# is built: the tests are the CI's (ci/shc.sh).

SHC_CYCLOPS_TEENASTRO_SITE = $(BR2_EXTERNAL_CYCLOPS_PATH)/../../shc_cyclops_teenastro
SHC_CYCLOPS_TEENASTRO_SITE_METHOD = local
SHC_CYCLOPS_TEENASTRO_LICENSE = GPL-3.0-only (program), GPL-3.0-or-later (TeenAstro), BSD-2-Clause (U8g2), BSD-3-Clause (OneButton)
SHC_CYCLOPS_TEENASTRO_LICENSE_FILES = upstream/LICENSE upstream/libraries/U8g2/LICENSE \
	upstream/libraries/OneButton/LICENSE

SHC_CYCLOPS_TEENASTRO_MAKE_OPTS = \
	CC="$(TARGET_CC)" \
	CXX="$(TARGET_CXX)" \
	CFLAGS="$(TARGET_CFLAGS)" \
	CXXFLAGS="$(TARGET_CXXFLAGS)"

# The Makefile's target, and the program it leaves.
ifeq ($(BR2_PACKAGE_SHC_CYCLOPS_TEENASTRO_RELAY),y)
SHC_CYCLOPS_TEENASTRO_TARGET = build/shc_cyclops_teenastro
SHC_CYCLOPS_TEENASTRO_PROGRAM = build/shc_cyclops_teenastro
ifeq ($(BR2_PACKAGE_SHC_CYCLOPS_TEENASTRO_SERIAL_FALLBACK),y)
SHC_CYCLOPS_TEENASTRO_TARGET += serial
define SHC_CYCLOPS_TEENASTRO_INSTALL_FALLBACK
	$(INSTALL) -D -m 0755 $(@D)/build/serial/shc_cyclops_teenastro \
		$(TARGET_DIR)/usr/bin/shc_cyclops_teenastro-serial
endef
endif
else
SHC_CYCLOPS_TEENASTRO_TARGET = serial
SHC_CYCLOPS_TEENASTRO_PROGRAM = build/serial/shc_cyclops_teenastro
endif

define SHC_CYCLOPS_TEENASTRO_BUILD_CMDS
	rm -rf $(@D)/build
	$(TARGET_MAKE_ENV) $(MAKE) -C $(@D) $(SHC_CYCLOPS_TEENASTRO_MAKE_OPTS) $(SHC_CYCLOPS_TEENASTRO_TARGET)
endef

define SHC_CYCLOPS_TEENASTRO_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/$(SHC_CYCLOPS_TEENASTRO_PROGRAM) \
		$(TARGET_DIR)/usr/bin/shc_cyclops_teenastro
	$(SHC_CYCLOPS_TEENASTRO_INSTALL_FALLBACK)
endef

$(eval $(generic-package))
