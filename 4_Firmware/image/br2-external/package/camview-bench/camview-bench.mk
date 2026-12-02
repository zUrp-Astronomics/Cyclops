################################################################################
#
# camview-bench
#
################################################################################
# SOURCE: cyclops — 4_Firmware/image/br2-external/package/camview-bench/camview-bench.mk
# AUTHOR: engineer
# DATE: 2026-10-17 (#151)
# STATUS: active — a BENCH TOOL, throwaway (its anchors: 4_Firmware/camview-bench/src/main.rs)
#
# The live camera view of the hand controller's image (4_Firmware/camview-bench/), on port 808:
# /usr/bin/camview-bench, started at boot by /etc/init.d/S60camview-bench through its supervisor
# /usr/lib/camview-bench/camview-run, its arguments in /etc/default/camview-bench — all four
# installed from this package, so that it leaves in one block. Built by the workspace's pinned
# rustc (build.sh), as cyclops-lx200. It runs the image's `cam` (rpi-libcamera).
#
# No version and no site: the source is the Rust workspace this BR2_EXTERNAL tree sits in, built in
# place, its build directories in Buildroot's. ci/image-shc.sh rebuilds it every time; by hand,
# `make camview-bench-rebuild all`.

CAMVIEW_BENCH_LICENSE = GPL-3.0-only
CAMVIEW_BENCH_DEPENDENCIES = rpi-libcamera

CAMVIEW_BENCH_WORKSPACE = $(abspath $(BR2_EXTERNAL_CYCLOPS_PATH)/../..)

# CYCLOPS_RUSTC is exported by ci/image-camera.sh.
define CAMVIEW_BENCH_BUILD_CMDS
	WORKSPACE=$(CAMVIEW_BENCH_WORKSPACE) \
		OUT=$(@D) \
		TARGET_CC="$(TARGET_CC)" \
		bash $(CAMVIEW_BENCH_PKGDIR)/build.sh
endef

define CAMVIEW_BENCH_INSTALL_TARGET_CMDS
	$(INSTALL) -D -m 0755 $(@D)/camview-bench $(TARGET_DIR)/usr/bin/camview-bench
	$(INSTALL) -D -m 0755 $(CAMVIEW_BENCH_PKGDIR)/camview-run \
		$(TARGET_DIR)/usr/lib/camview-bench/camview-run
	$(INSTALL) -D -m 0644 $(CAMVIEW_BENCH_PKGDIR)/camview-bench.default \
		$(TARGET_DIR)/etc/default/camview-bench
endef

define CAMVIEW_BENCH_INSTALL_INIT_SYSV
	$(INSTALL) -D -m 0755 $(CAMVIEW_BENCH_PKGDIR)/S60camview-bench \
		$(TARGET_DIR)/etc/init.d/S60camview-bench
endef

$(eval $(generic-package))
