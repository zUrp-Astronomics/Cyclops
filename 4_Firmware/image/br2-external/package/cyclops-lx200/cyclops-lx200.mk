################################################################################
#
# cyclops-lx200
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/cyclops-lx200/cyclops-lx200.mk
# AUTHOR: engineer
# DATE: 2026-10-17 (#131)
# STATUS: active
#
# The LX200 server of the apps and the TCP spy (4_Firmware/lx200/, crate cyclops-lx200), for the
# hand controller's image: /usr/bin/cyclops-lx200, started at boot by /etc/init.d/S50lx200, and
# /usr/bin/cyclops-lx200-spy, run by hand. Built by the workspace's pinned rustc (build.sh says how,
# and what it checks), as cyclops-camera's programs are.
#
# No version and no site: Buildroot downloads nothing. The source is the Rust workspace this
# BR2_EXTERNAL tree sits in (4_Firmware/), built in place by cargo, its build directories in
# Buildroot's (CARGO_TARGET_DIR) so that the workspace's own target/ is not touched. Without a
# version Buildroot does not see changes to the source: ci/image-shc.sh rebuilds the package every
# time; by hand, `make cyclops-lx200-rebuild all`.

CYCLOPS_LX200_LICENSE = GPL-3.0-only (Cyclops; its port of TeenAstro's codec, GPL-3.0-or-later upstream), MIT (tokio)

CYCLOPS_LX200_WORKSPACE = $(abspath $(BR2_EXTERNAL_CYCLOPS_PATH)/../..)

# CYCLOPS_RUSTC is exported by ci/image-camera.sh.
define CYCLOPS_LX200_BUILD_CMDS
	WORKSPACE=$(CYCLOPS_LX200_WORKSPACE) \
		OUT=$(@D) \
		TARGET_CC="$(TARGET_CC)" \
		bash $(CYCLOPS_LX200_PKGDIR)/build.sh
endef

define CYCLOPS_LX200_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/cyclops-lx200 $(TARGET_DIR)/usr/bin/cyclops-lx200
	$(INSTALL) -D -m 0755 $(@D)/cyclops-lx200-spy $(TARGET_DIR)/usr/bin/cyclops-lx200-spy
endef

$(eval $(generic-package))
