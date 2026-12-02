################################################################################
#
# phd2
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/phd2/phd2.mk
# AUTHOR: engineer
# DATE: 2026-10-18 (#195)
# STATUS: active
#
# PHD2 v2.6.14, the release the PPA ppa:pch/phd2 ships and the workshop's protocol was read on
# (ref/teenastro-transfert/reports/mesure-memoire-cm0.md), for the PHD2 measurement image. The tag
# is checked on github.com to name PHD2_COMMIT before the build (ci/image-phd2.sh); the archive
# against phd2.hash.
#
# Every dependency from Buildroot or from this BR2_EXTERNAL tree, none downloaded by PHD2's own
# CMake (Buildroot builds offline):
# - USE_SYSTEM_LIBINDI: the image's INDI 2.2.5 (package/indi/; PHD2 asks for >= 2.0.0,
#   thirdparty/thirdparty.cmake:487), instead of the INDI v2.1.6 client PHD2 would clone and
#   build with git; with it libnova and zlib;
# - USE_SYSTEM_LIBUSB: Buildroot's libusb, instead of the copy of 1.0.21 PHD2 carries;
# - USE_SYSTEM_GTEST: Buildroot's googletest, instead of a download — the Gaussian-process
#   guider's tests are built with PHD2 (contributions/MPI_IS_gaussian_process/CMakeLists.txt),
#   and not installed;
# - OPENSOURCE_ONLY: none of the camera vendors' SDKs (ZWO, QHY, ToupTek, SVBony, Player One,
#   OGMA), binary libraries PHD2 fetches or carries for x86 and ARM. The PPA's PHD2 links them;
#   this one does not map them — the measurement says so (image/README.md);
# - OpenCV, which PHD2 requires on Linux for its webcam camera (CMakeLists.txt:827): Buildroot's
#   opencv4 with highgui, videoio and what they need, no GUI backend of its own;
# - wxWidgets 3.2.11, GTK 3 (package/wxwidgets/), through its wx-config in staging.
#
# Installed: /usr/bin/phd2 (PHD2's shell wrapper), /usr/bin/phd2.bin, /usr/share/phd2 (help,
# locales). It needs an X display: it calls XInitThreads (src/phd.cpp:128) and links Xlib
# (CMakeLists.txt:829); the image runs it on Xvfb.

PHD2_VERSION = 2.6.14
PHD2_COMMIT = 03374a8385f4f3a26c00858ffddbe94ce43f447f
PHD2_SITE = $(call github,OpenPHDGuiding,phd2,v$(PHD2_VERSION))
PHD2_LICENSE = BSD-3-Clause
PHD2_LICENSE_FILES = LICENSE.txt
PHD2_DEPENDENCIES = \
	cfitsio \
	eigen \
	gtest \
	indi \
	libcurl \
	libnova \
	libusb \
	opencv4 \
	wxwidgets \
	xlib_libX11 \
	zlib
PHD2_CONF_OPTS = \
	-DUSE_SYSTEM_LIBINDI=ON \
	-DUSE_SYSTEM_LIBUSB=ON \
	-DUSE_SYSTEM_GTEST=ON \
	-DOPENSOURCE_ONLY=ON \
	-DwxWidgets_PREFIX_DIRECTORY=$(STAGING_DIR)/usr

$(eval $(cmake-package))
