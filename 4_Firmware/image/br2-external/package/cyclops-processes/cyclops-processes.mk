################################################################################
#
# cyclops-processes
#
################################################################################
#
# The supervisor, the liaison and the collector (4_Firmware/supervisor/, 4_Firmware/liaison/,
# 4_Firmware/collector/), for the product image: /usr/bin/cyclops-supervisor, started at boot by
# /etc/init.d/S41cyclops, and /usr/bin/cyclops-liaison and /usr/bin/cyclops-collector, which the
# supervisor starts (board/zero2w-ost/). Built by the
# workspace's pinned rustc (build.sh says how, and what it checks), as cyclops-camera's programs
# are, with the same toolchain.
#
# No version and no site: Buildroot downloads nothing. The source is the Rust workspace this
# BR2_EXTERNAL tree sits in (4_Firmware/), built in place by cargo, its build directories in
# Buildroot's (CARGO_TARGET_DIR) so that the workspace's own target/ is not touched. Without a
# version Buildroot does not see changes to the source: ci/image-ost.sh rebuilds the package every
# time; by hand, `make cyclops-processes-rebuild all`.

# The crates they link carry their own licences, each accepted by 4_Firmware/deny.toml (cargo-deny,
# in the suite).
CYCLOPS_PROCESSES_LICENSE = GPL-3.0-only (Cyclops); the crates' own, checked by 4_Firmware/deny.toml

CYCLOPS_PROCESSES_WORKSPACE = $(abspath $(BR2_EXTERNAL_CYCLOPS_PATH)/../..)

# CYCLOPS_RUSTC is exported by ci/image-camera.sh.
define CYCLOPS_PROCESSES_BUILD_CMDS
	WORKSPACE=$(CYCLOPS_PROCESSES_WORKSPACE) \
		OUT=$(@D) \
		TARGET_CC="$(TARGET_CC)" \
		bash $(CYCLOPS_PROCESSES_PKGDIR)/build.sh
endef

define CYCLOPS_PROCESSES_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/cyclops-supervisor $(TARGET_DIR)/usr/bin/cyclops-supervisor
	$(INSTALL) -D -m 0755 $(@D)/cyclops-liaison $(TARGET_DIR)/usr/bin/cyclops-liaison
	$(INSTALL) -D -m 0755 $(@D)/cyclops-collector $(TARGET_DIR)/usr/bin/cyclops-collector
endef

$(eval $(generic-package))
