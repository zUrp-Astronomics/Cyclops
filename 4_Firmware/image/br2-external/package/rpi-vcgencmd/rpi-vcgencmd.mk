################################################################################
#
# rpi-vcgencmd
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/rpi-vcgencmd/rpi-vcgencmd.mk
# AUTHOR: engineer
# DATE: 2026-10-18 (#195)
# STATUS: active
#
# vcgencmd from github.com/raspberrypi/utils at commit ebc4a56 (2026-09-14; vcgencmd.c unchanged
# since 2026-05-26), for the PHD2 measurement image: `vcgencmd get_throttled` reads the firmware's
# under-voltage, frequency capping and throttling bits, now and since boot, through /dev/vcio. One C
# file, compiled here as its own CMakeLists.txt does (no library); the rest of the repository is
# not built.

RPI_VCGENCMD_VERSION = ebc4a56bac3a896d5c14e56fe27dcd6cb36dd373
RPI_VCGENCMD_SITE = $(call github,raspberrypi,utils,$(RPI_VCGENCMD_VERSION))
RPI_VCGENCMD_LICENSE = BSD-3-Clause
RPI_VCGENCMD_LICENSE_FILES = LICENCE

define RPI_VCGENCMD_BUILD_CMDS
	$(TARGET_CC) $(TARGET_CFLAGS) $(TARGET_LDFLAGS) \
		-o $(@D)/vcgencmd/vcgencmd $(@D)/vcgencmd/vcgencmd.c
endef

define RPI_VCGENCMD_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/vcgencmd/vcgencmd $(TARGET_DIR)/usr/bin/vcgencmd
endef

$(eval $(generic-package))
