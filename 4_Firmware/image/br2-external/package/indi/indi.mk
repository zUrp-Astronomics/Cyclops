################################################################################
#
# indi
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/indi/indi.mk
# AUTHOR: engineer
# DATE: 2026-10-16 (the product image: 2026-10-16, #101)
# STATUS: active
#
# INDI core, absent from Buildroot 2026.08: PHD2's image asks for it (package/phd2/Config.in). 2.2.5,
# the version the INDI driver of the mount was built and tested against in CI (#82), until the
# driver was removed from the tree (#364; its last state: commit 8b1c9f1). It departs from the
# 2.2.4 OST's own CI builds against (OST's CI/Dockerfile.build, `indi-deps/2.2.4`) on purpose: OST
# asks only for INDI >= 2.0 (its debian/control).
# Built as INDI ships it: libraries, indiserver, tools and its own drivers.
#
# Off: the Qt client (OST uses the POSIX one), the static libraries, the examples, the tests,
# XISF (libxisf is not in Buildroot), udev rules (the image runs mdev).

INDI_VERSION = 2.2.5
INDI_SITE = $(call github,indilib,indi,v$(INDI_VERSION))
INDI_LICENSE = LGPL-2.1+ (libraries), GPL-2.0+ (drivers), BSD-3-Clause (some files)
INDI_LICENSE_FILES = LICENSE COPYING.LGPL COPYING.GPL COPYING.BSD
INDI_INSTALL_STAGING = YES
INDI_DEPENDENCIES = cfitsio fftw-double gsl jpeg libcurl libev libnova libusb zlib
INDI_CONF_OPTS = \
	-DINDI_BUILD_SERVER=ON \
	-DINDI_BUILD_CLIENT=ON \
	-DINDI_BUILD_DRIVERS=ON \
	-DINDI_BUILD_COMMON=ON \
	-DINDI_BUILD_QT_CLIENT=OFF \
	-DINDI_BUILD_SHARED=ON \
	-DINDI_BUILD_STATIC=OFF \
	-DINDI_BUILD_EXAMPLES=OFF \
	-DINDI_BUILD_UNITTESTS=OFF \
	-DINDI_BUILD_INTEGTESTS=OFF \
	-DINDI_BUILD_XISF=OFF \
	-DINDI_INSTALL_UDEV_RULES=OFF \
	-DBUILD_TESTING=OFF

$(eval $(cmake-package))
