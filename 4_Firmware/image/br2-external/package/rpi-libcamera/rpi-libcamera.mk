################################################################################
#
# rpi-libcamera
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/rpi-libcamera/rpi-libcamera.mk
# AUTHOR: engineer
# DATE: 2026-10-16 (the product image: 2026-10-16, #101; the hand controller's image too, #124: 2026-10-17)
# STATUS: active
#
# libcamera, Raspberry Pi's fork, in place of Buildroot 2026.08's libcamera (upstream v0.7.1):
# the Cyclops binaries are built for the libcamera of Raspberry Pi OS trixie,
# libcamera-dev 0.7.2+rpt20261009-1 (ci/build-pi.sh), whose C++20 headers and properties the
# patched libcamera-rs of 4_Firmware/vendor/ is written against — upstream's are not those. A
# package of its own, not Buildroot's libcamera with another version: a BR2_EXTERNAL tree cannot
# redefine an in-tree package, and Config.in keeps the two apart.
#
# The source: the tag v0.7.2+rpt20261009 of github.com/raspberrypi/libcamera, commit
# c682979b50695b93526adb1e66db33743484b63b (a lightweight tag: the tag names the commit itself).
# Downloaded by git at that commit — a tag can move, a commit cannot — as the reproducible
# tarball Buildroot makes of it, checked against rpi-libcamera.hash.
#
# Built as Buildroot builds its own libcamera (package/libcamera/libcamera.mk in Buildroot
# 2026.08, whose dependencies, options and IPA strip hook are taken here), with:
# - the Raspberry Pi pipeline for the Zero 2 W's SoC, rpi/vc4, and its IPA, alone — rpi/pisp (the
#   Pi 5's, which needs libpisp) is out. The IPA installs the fork's sensor tuning files, the
#   IMX296's (imx296.json, imx296_mono.json) and the IMX477's (imx477*.json) among them;
# - cam, libcamera's command line tool, which lists the cameras and their modes (libevent), with
#   none of its outputs (KMS, SDL, JPEG, DNG): it captures to files or nowhere;
# - every other optional feature off (-Dauto_features=disabled): no udev (the image runs mdev;
#   libcamera then enumerates the media devices itself, without hotplug), no V4L2 compatibility
#   layer (on by default in this fork), no Python, no GStreamer, no tracing, no neural network
#   AWB.
#
# The version libcamera reports: its build asks git (utils/gen-version.sh) unless the source holds
# a .tarball-version, as a `meson dist` tarball does. Buildroot's tarball has neither .git nor that
# file, and the source directory sits inside the cyclops checkout: git would answer with cyclops's
# commit. The post-extract hook writes .tarball-version with what gen-version.sh prints at the
# tag, 0.7.2+rpt20261009 (libcamera_version 0.7.2, soname libcamera.so.0.7, pkg-config 0.7.2:
# what the vendored libcamera crate selects its tables by); GIT_DIR=/nonexistent besides, as for
# ostserver. ci/image-camera.sh checks the version the library carries.

RPI_LIBCAMERA_VERSION = c682979b50695b93526adb1e66db33743484b63b
RPI_LIBCAMERA_TAG = v0.7.2+rpt20261009
RPI_LIBCAMERA_SITE = https://github.com/raspberrypi/libcamera.git
RPI_LIBCAMERA_SITE_METHOD = git
RPI_LIBCAMERA_DEPENDENCIES = \
	host-openssl \
	host-pkgconf \
	host-python-jinja2 \
	host-python-ply \
	host-python-pyyaml \
	gnutls \
	libevent \
	libyaml
RPI_LIBCAMERA_CONF_ENV = GIT_DIR=/nonexistent
RPI_LIBCAMERA_NINJA_ENV = GIT_DIR=/nonexistent
RPI_LIBCAMERA_CONF_OPTS = \
	-Dauto_features=disabled \
	-Dandroid=disabled \
	-Ddocumentation=disabled \
	-Dtest=false \
	-Dwerror=false \
	-Dpipelines=rpi/vc4 \
	-Dipas=rpi/vc4 \
	-Dcam=enabled \
	-Dv4l2=disabled \
	-Dqcam=disabled \
	-Dlc-compliance=disabled
RPI_LIBCAMERA_INSTALL_STAGING = YES
RPI_LIBCAMERA_LICENSE = \
	BSD-2-Clause (raspberrypi), \
	CC-BY-SA-4.0 (doc), \
	CC0-1.0 (meson build system), \
	GPL-2.0 with Linux-syscall-note or BSD-3-Clause (linux kernel headers), \
	GPL-2.0+ (utils), \
	LGPL-2.1+ (library), \
	MIT (qcam/assets/feathericons)
RPI_LIBCAMERA_LICENSE_FILES = \
	LICENSES/BSD-2-Clause.txt \
	LICENSES/BSD-3-Clause.txt \
	LICENSES/CC-BY-SA-4.0.txt \
	LICENSES/CC0-1.0.txt \
	LICENSES/GPL-2.0-only.txt \
	LICENSES/GPL-2.0-or-later.txt \
	LICENSES/LGPL-2.1-or-later.txt \
	LICENSES/Linux-syscall-note.txt \
	LICENSES/MIT.txt

RPI_LIBCAMERA_CXXFLAGS = $(TARGET_CXXFLAGS) -faligned-new

define RPI_LIBCAMERA_TARBALL_VERSION
	echo '$(patsubst v%,%,$(RPI_LIBCAMERA_TAG))' >$(@D)/.tarball-version
endef
RPI_LIBCAMERA_POST_EXTRACT_HOOKS += RPI_LIBCAMERA_TARBALL_VERSION

# Buildroot's libcamera.mk, as it is: the open-source IPA modules are signed at install, and
# loaded in the camera's process only if the signature matches the file; Buildroot strips the
# target's binaries after that, so they are stripped here first, the same way.
RPI_LIBCAMERA_STRIP_FIND_CMD = \
	find $(@D)/buildroot-build/src/ipa \
	$(if $(call qstrip,$(BR2_STRIP_EXCLUDE_FILES)), \
		-not \( $(call findfileclauses,$(call qstrip,$(BR2_STRIP_EXCLUDE_FILES))) \) ) \
	-type f -name 'ipa_*.so' -print0

define RPI_LIBCAMERA_BUILD_STRIP_IPA_SO
	$(RPI_LIBCAMERA_STRIP_FIND_CMD) | xargs --no-run-if-empty -0 $(STRIPCMD)
endef

RPI_LIBCAMERA_POST_BUILD_HOOKS += RPI_LIBCAMERA_BUILD_STRIP_IPA_SO

$(eval $(meson-package))
