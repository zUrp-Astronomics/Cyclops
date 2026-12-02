################################################################################
#
# cyclops-camera
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/cyclops-camera/cyclops-camera.mk
# AUTHOR: engineer
# DATE: 2026-10-16 (the product image: 2026-10-16, #101; the hand controller's image too, #124: 2026-10-17)
# STATUS: active
#
# The camera's programs of the product image and of the hand controller's image: cyclops-capture and cyclops-solve, built against
# the image's libcamera (rpi-libcamera) by the workspace's pinned rustc (build.sh says how, and
# what it checks), and the plate-solving databases of both sensors with their records — imx296-16mm,
# generated during the build by ci/bench-data.sh as for the measurement image, and the committed
# test-20-24 — in /usr/share/cyclops/db/.
#
# No version and no site: Buildroot downloads nothing. The source is the Rust workspace this
# BR2_EXTERNAL tree sits in (4_Firmware/), built in place by cargo, the build directories kept in
# Buildroot's (CARGO_TARGET_DIR) so that the workspace's own target/ is not touched. The compiler
# is the workspace's pinned rustc, through the rustup ci/image-camera.sh installed; Buildroot's
# host-rust is never used. Without a version, Buildroot does not see changes to the source:
# ci/image-camera.sh rebuilds the package every time; by hand, `make cyclops-camera-rebuild all`.

CYCLOPS_CAMERA_LICENSE = GPL-3.0-only
CYCLOPS_CAMERA_DEPENDENCIES = host-pkgconf rpi-libcamera

CYCLOPS_CAMERA_WORKSPACE = $(abspath $(BR2_EXTERNAL_CYCLOPS_PATH)/../..)

# CYCLOPS_RUSTC and CYCLOPS_CAMERA_DATA are exported by ci/image-camera.sh.
define CYCLOPS_CAMERA_BUILD_CMDS
	WORKSPACE=$(CYCLOPS_CAMERA_WORKSPACE) \
		OUT=$(@D) \
		TARGET_CC="$(TARGET_CC)" \
		TARGET_CXX="$(TARGET_CXX)" \
		STAGING_DIR=$(STAGING_DIR) \
		PKG_CONFIG=$(PKG_CONFIG_HOST_BINARY) \
		bash $(CYCLOPS_CAMERA_PKGDIR)/build.sh
endef

define CYCLOPS_CAMERA_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/cyclops-capture $(TARGET_DIR)/usr/bin/cyclops-capture
	$(INSTALL) -D -m 0755 $(@D)/cyclops-solve $(TARGET_DIR)/usr/bin/cyclops-solve
	rm -rf $(TARGET_DIR)/usr/share/cyclops/db
	mkdir -p $(TARGET_DIR)/usr/share/cyclops/db
	cp -a $(CYCLOPS_CAMERA_DATA)/db/imx296-16mm.t3db $(CYCLOPS_CAMERA_DATA)/db/imx296-16mm.record \
		$(CYCLOPS_CAMERA_DATA)/db/test-20-24.t3db $(CYCLOPS_CAMERA_DATA)/db/test-20-24.record \
		$(TARGET_DIR)/usr/share/cyclops/db/
endef

$(eval $(generic-package))
